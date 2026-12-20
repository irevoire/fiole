//! Run with `cargo run --release -p fjall-wal-poison` (needs about 3 GB of RAM).

use fiole::codec::{Bytes, Str};
use fiole::{Database, KeyspaceCreateOptions};

fn main() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::builder(dir.path()).unwrap();
    let ks = db
        .keyspace::<Str, Bytes>("items", KeyspaceCreateOptions::default)
        .unwrap();

    // 3 incompressible values of 400 MiB: each is under the 512 MiB limit
    let mut wtxn = db.write_tx().unwrap();
    for i in 0..3 {
        ks.insert(
            &mut wtxn,
            &format!("big-{i}"),
            &rand::random_iter()
                .take(400 * 1024 * 1024)
                .collect::<Vec<u8>>(),
        )
        .unwrap();
    }
    // fail but doesn't since we never exceeded the 500MiB limit
    println!("big commit: {:?}", wtxn.commit());

    // panics: called `Result::unwrap()` on an `Err` value: Poisoned
    let mut wtxn = db.write_tx().unwrap();
    ks.insert(&mut wtxn, "small", b"value").unwrap();
    wtxn.commit().unwrap().unwrap();
}
