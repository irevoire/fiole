//! A todo list in your terminal backed by fiole and clap.
//!
//! The structure of the database is the following:
//! | Key    | Value |
//! | ------ | ----- |
//! | TaskId | Task  |
//!
//! ```text
//! cargo run -p todo -- add Pet Kefir
//! cargo run -p todo -- add Feed Kefir
//! cargo run -p todo -- done 1
//! cargo run -p todo -- list
//! cargo run -p todo -- clean
//! ```
//!
//! The tasks are kept in the folder given by `--db` or `FIOLE_TODO_DB`, or in your
//! temporary directory, so they're still there the next time you run it.

use std::error::Error;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use fiole::codec::{OrderedU32, Text};
use fiole::{Database, Fiole, Keyspace, KeyspaceCreateOptions};

/// A todo list in your terminal, backed by fiole.
#[derive(Parser)]
struct Cli {
    /// The folder of the database [default: a `fiole-todo` folder in your temporary directory]
    #[arg(long, env = "FIOLE_TODO_DB")]
    db: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Add a task
    Add {
        #[arg(required = true)]
        title: Vec<String>,
    },
    /// Mark a task as done
    Done { id: u32 },
    /// Mark a task as not done
    Undo { id: u32 },
    /// Remove a task
    Rm { id: u32 },
    /// Remove all the finished tasks
    Clean,
    /// List the tasks, the default
    List,
}

/// The status of the task. An enum is written as its discriminant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Fiole)]
enum Status {
    Todo = 0,
    Done = 1,
}

/// A task. The fields are written one after the other.
/// This means `Task { status: Status::Todo, title: "Hello" }`
/// Would be stored as `b"\0Hello"` and nothing more.
#[derive(Debug, Fiole)]
struct Task {
    #[fiole(codec = Status)]
    status: Status,
    // The last field reads every byte left, no need to store its length
    #[fiole(codec = Text<String>)]
    title: String,
}

/// That's the keyspace we uses to store our tasks. They're keyed by their
/// task id.
/// The task id is encoded as an `Ordered*` so it gets automatically sorted
/// by `fjall` which then let use iterate over all the tasks in their enqueued
/// order.
type Tasks = Keyspace<OrderedU32, Task>;

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let path = cli
        .db
        .unwrap_or_else(|| std::env::temp_dir().join("fiole-todo"));
    let db = Database::builder(&path)?;
    let tasks: Tasks = db.keyspace("tasks", KeyspaceCreateOptions::default)?.into();

    // Everything goes through a transaction. We either succeed or fail but never write partial update.
    let mut wtxn = db.write_tx()?;
    match cli.command.unwrap_or(Command::List) {
        Command::Add { title } => {
            // Since the keys are sorted, the last one is the biggest id
            let id = match tasks.last_key_value(&wtxn) {
                Some(guard) => guard.key()? + 1,
                None => 1,
            };
            let task = Task {
                status: Status::Todo,
                title: title.join(" "),
            };
            tasks.insert(&mut wtxn, &id, &task)?;
            println!("Added task {id}: {}", task.title);
        }
        Command::Done { id } => set_status(&tasks, &mut wtxn, id, Status::Done)?,
        Command::Undo { id } => set_status(&tasks, &mut wtxn, id, Status::Todo)?,
        Command::Rm { id } => match tasks.take(&mut wtxn, &id)? {
            Some(task) => println!("Removed task {id}: {}", task.title),
            None => return Err(format!("there is no task {id}").into()),
        },
        Command::Clean => {
            // The iterator reads the transaction as it was when it was
            // created, so we can remove the tasks while we iterate.
            let mut removed = 0;
            for guard in tasks.iter(&wtxn) {
                let (id, task) = guard.into_inner()?;
                if task.status == Status::Done {
                    tasks.remove(&mut wtxn, &id)?;
                    removed += 1;
                }
            }
            println!("Removed {removed} finished task(s)");
        }
        Command::List => list(&tasks, &wtxn)?,
    }

    // The outer error is an I/O error, the inner one a conflict with another
    // transaction that ran at the same time.
    wtxn.commit()??;
    Ok(())
}

fn set_status(
    tasks: &Tasks,
    wtxn: &mut fiole::Wtxn,
    id: u32,
    status: Status,
) -> Result<(), Box<dyn Error>> {
    let Some(mut task) = tasks.get(wtxn, &id)? else {
        return Err(format!("there is no task {id}").into());
    };
    task.status = status;
    tasks.insert(wtxn, &id, &task)?;
    println!("Task {id} is now {status:?}: {}", task.title);
    Ok(())
}

fn list(tasks: &Tasks, rtxn: &fiole::Rtxn) -> Result<(), Box<dyn Error>> {
    if tasks.is_empty(rtxn)? {
        println!("Nothing to do, enjoy your day!");
        return Ok(());
    }
    let mut left = 0;
    for guard in tasks.iter(rtxn) {
        let (id, task) = guard.into_inner()?;
        let check = match task.status {
            Status::Todo => {
                left += 1;
                ' '
            }
            Status::Done => 'x',
        };
        println!("[{check}] {id:>3}  {}", task.title);
    }
    println!("{left} task(s) left");
    Ok(())
}
