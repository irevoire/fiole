//! Bookmarks system with tags in your terminal, backed by fiole and clap.
//!
//! The rough idea is to let you save (bookmark) websites with associated tags.
//! Then you can list all the tags, or list only the tags containing a specific
//! tag.
//!
//! Everything lives in a single fjall keyspace, split in parts by the
//! `Schema` enum. Each variant is a "table" whose keys start with the
//! variant's tag. The structure of the database is the following:
//!
//! | Part                   | Key                     | Value      |
//! | ---------------------- | ----------------------- | ---------- |
//! | `Meta(Version)`        | ()                      | u32        |
//! | `Meta(NextId)`         | ()                      | u32        |
//! | `Bookmarks`            | id                      | `Bookmark` |
//! | `TagsOf`               | (id, tag)               | ()         |
//! | `ByTag`                | (tag, id)               | ()         |
//!
//! `TagsOf` and `ByTag` maps the id with the tag in both order.
//!
//! ```text
//! cargo run -p bookmarks -- add https://docs.rs/fiole --title "fiole docs" --tag rust --tag db
//! cargo run -p bookmarks -- add https://fjall-rs.github.io --tag db
//! cargo run -p bookmarks -- list --tag db
//! cargo run -p bookmarks -- tags
//! cargo run -p bookmarks -- rm 1
//! cargo run -p bookmarks -- dump
//! ```
//!
//! The bookmarks are kept in the folder given by `--db` or `FIOLE_BOOKMARKS_DB`,
//! or in your temporary directory.

use std::error::Error;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use fiole::codec::{OrderedU32, Str, Terminated, Text, Unit};
use fiole::{Database, Fiole, Keyspace, KeyspaceCreateOptions, Parts, Root, Rtxn, Wtxn};

/// Bookmarks with tags in your terminal, backed by fiole.
#[derive(Parser)]
struct Cli {
    /// The folder of the database [default: a `fiole-bookmarks` folder in your temporary directory]
    #[arg(long, env = "FIOLE_BOOKMARKS_DB")]
    db: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Add a bookmark
    Add {
        /// The url of the website
        url: String,
        /// The title of the page
        #[arg(long)]
        title: Option<String>,
        /// Can be given several times
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    /// Remove a bookmark
    Rm { id: u32 },
    /// List the bookmarks, the default
    List {
        /// Only list the bookmarks with this tag
        #[arg(long)]
        tag: Option<String>,
    },
    /// List the tags, with how many bookmarks have them
    Tags,
    /// Print every key of the database, decoded into the schema
    Dump,
}

/// The entry point of all the keys in the database.
#[derive(Debug, Fiole)]
#[repr(u8)]
enum Schema {
    /// A part split further by another enum.
    #[fiole(value = Parts)]
    Meta(#[fiole(codec = Meta)] Meta) = 0,
    /// The bookmarks, by id.
    #[fiole(value = Bookmark)]
    Bookmarks(#[fiole(codec = OrderedU32)] u32) = 1,
    /// The tags of each bookmark. The value is empty, we're only using the composite key.
    #[fiole(value = Unit)]
    TagsOf {
        /// The id of the bookmark
        #[fiole(codec = OrderedU32)]
        id: u32,
        /// The tag linked to this bookmark. It's capable of using the `Text`
        /// codec because it's the last element of the key. Otherwise it would
        /// requires a self delimited key.
        #[fiole(codec = Text<String>)]
        tag: String,
    } = 2,
    /// The bookmarks of each tag. Since the tag comes first this time, it
    /// needs to know where it ends. That's why we're using the `Terminated`
    /// codec on top of `Text`.
    #[fiole(value = Unit)]
    ByTag {
        #[fiole(codec = Terminated<Text<String>>)]
        tag: String,
        #[fiole(codec = OrderedU32)]
        id: u32,
    } = 3,
}

/// Single rows describing the database. Their tags are their names, which
/// reads well in a dump: `Version` is stored under `b"\0version\0"`.
/// In the general case we always recommand to use the smallest keys possible
/// for better performances, so it would be better to keep the default that
/// uses the discriminant of the enum as the key on a single byte.
#[derive(Debug, Fiole)]
#[fiole(rename_all = "snake_case", tag = Terminated<Str>)]
enum Meta {
    /// The version of the schema/database. That's often a useful information
    /// to store if you plan to update the schema of your database one day.
    #[fiole(value = OrderedU32)]
    Version,
    /// The id of the next bookmark. We can't just look at the list of used
    /// id otherwise we might re-use the id of removed bookmarks.
    #[fiole(value = OrderedU32)]
    NextId,
}

#[derive(Debug, Fiole)]
struct Bookmark {
    #[fiole(codec = Terminated<Text<String>>)]
    url: String,
    #[fiole(codec = Text<String>)]
    title: String,
}

/// Bump it when the schema changes in a way the old data can't be read.
const VERSION: u32 = 1;

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let path = cli
        .db
        .unwrap_or_else(|| std::env::temp_dir().join("fiole-bookmarks"));
    let db = Database::builder(&path)?;
    // `#[derive(Fiole)]` gives the schema a way to open the keyspace it splits
    let root = Schema::keyspace(&db, "bookmarks", KeyspaceCreateOptions::default)?;

    // Each part represent a keyspace of the enum.
    // The constant have been automatically created by the `#[derive(Fiole)]`.
    let meta = root.part(Schema::META)?;
    let bookmarks = root.part(Schema::BOOKMARKS)?;
    let tags_of = root.part(Schema::TAGS_OF)?;
    let by_tag = root.part(Schema::BY_TAG)?;

    let mut wtxn = db.write_tx()?;
    let version = meta.part(Meta::VERSION)?;
    match version.get(&wtxn, &())? {
        Some(VERSION) => (),
        None => version.insert(&mut wtxn, &(), &VERSION)?,
        Some(other) => return Err(format!("the database is at version {other}").into()),
    }

    match cli.command.unwrap_or(Command::List { tag: None }) {
        Command::Add { url, title, tags } => {
            let next_id = meta.part(Meta::NEXT_ID)?;
            let id = next_id.get(&wtxn, &())?.unwrap_or(1);
            next_id.insert(&mut wtxn, &(), &(id + 1))?;

            let title = title.unwrap_or_else(|| url.clone());
            bookmarks.insert(&mut wtxn, &id, &Bookmark { url, title })?;
            for tag in tags {
                tags_of.insert(&mut wtxn, &(id, tag.clone()), &())?;
                by_tag.insert(&mut wtxn, &(tag, id), &())?;
            }
            println!("Added bookmark {id}");
        }
        Command::Rm { id } => {
            let Some(bookmark) = bookmarks.take(&mut wtxn, &id)? else {
                return Err(format!("there is no bookmark {id}").into());
            };
            // For all the tags contained in this bookmark, we must find and
            // remove ourselve.
            let its_tags = tags_of.prefixed(&id)?;
            for guard in its_tags.iter(&wtxn) {
                let tag = guard.key()?;
                by_tag.remove(&mut wtxn, &(tag, id))?;
            }
            its_tags.clear(&mut wtxn)?;
            println!("Removed bookmark {id}: {}", bookmark.title);
        }
        Command::List { tag: None } => {
            for guard in bookmarks.iter(&wtxn) {
                let (id, bookmark) = guard.into_inner()?;
                print_bookmark(&tags_of, &wtxn, id, &bookmark)?;
            }
        }
        Command::List { tag: Some(tag) } => {
            // The ids of the bookmarks with this tag, in order
            for guard in by_tag.prefixed(&tag)?.iter(&wtxn) {
                let id = guard.key()?;
                let bookmark = bookmarks.get(&wtxn, &id)?.ok_or("missing bookmark")?;
                print_bookmark(&tags_of, &wtxn, id, &bookmark)?;
            }
        }
        Command::Tags => {
            // The keys are sorted by tag, so the same tags follow each other
            let mut counts: Vec<(String, usize)> = Vec::new();
            for guard in by_tag.iter(&wtxn) {
                let (tag, _id) = guard.key()?;
                match counts.last_mut() {
                    Some((last, count)) if *last == tag => *count += 1,
                    _ => counts.push((tag, 1)),
                }
            }
            for (tag, count) in counts {
                println!("{tag:<20} {count}");
            }
        }
        Command::Dump => dump(&root, &wtxn)?,
    }

    wtxn.commit()??;
    Ok(())
}

fn print_bookmark(
    tags_of: &Keyspace<(OrderedU32, Text<String>), Unit>,
    rtxn: &Rtxn,
    id: u32,
    bookmark: &Bookmark,
) -> Result<(), Box<dyn Error>> {
    let tags = tags_of
        .prefixed(&id)?
        .iter(rtxn)
        .map(|guard| guard.key().map(|tag| format!("#{tag}")))
        .collect::<Result<Vec<_>, _>>()?;
    println!(
        "{id:>3}  {}  <{}>  {}",
        bookmark.title,
        bookmark.url,
        tags.join(" ")
    );
    Ok(())
}

/// Every key of the keyspace, as raw bytes and decoded back into the schema.
fn dump(root: &Keyspace<Schema, Parts, Root>, wtxn: &Wtxn) -> Result<(), Box<dyn Error>> {
    for guard in root.iter(wtxn) {
        let raw = guard.raw_key()?;
        let escaped = raw.escape_ascii().to_string();
        let key = root.decode_key(raw).ok_or("not a key of the schema")??;
        println!("{escaped:<40} {key:?}");
    }
    Ok(())
}
