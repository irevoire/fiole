//! `#[derive(Fiole)]` on enums split in parts.
//! Each variant is a part of a keyspace.
//! Its tag is the prefix of the keys of the part.

use byteorder::BigEndian;

use crate::codec::{OrderedI64, OrderedU32, Str, Terminated, Text, U8, U16, Unit};
use crate::{Database, Fiole, Keyspace, KeyspaceCreateOptions, Part, Parts, Root};

/// The key of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Fiole)]
struct TaskId {
    #[fiole(codec = OrderedU32)]
    id: u32,
}

/// Everything stored in the `main` keyspace.
/// Its tags are written with `Bovin<u64>`, the default.
#[derive(Debug, Clone, PartialEq, Eq, Fiole)]
#[repr(u8)]
enum Main {
    /// The task queue. It's split in parts too.
    #[fiole(value = Parts)]
    Queue(#[fiole(codec = Queue)] Queue) = 0,
    /// The name of each user.
    #[fiole(value = Str)]
    Users(#[fiole(codec = OrderedU32)] u32) = 1,
    /// What Kefir ate, by when and from which bowl.
    #[fiole(value = Str)]
    Meals {
        #[fiole(codec = OrderedI64)]
        at: i64,
        #[fiole(codec = U8)]
        bowl: u8,
    } = 2,
    /// A note for each of Kefir's events.
    #[fiole(value = Str)]
    Events(#[fiole(codec = Event)] Event) = 3,
    /// The parts of each dog, by its id.
    #[fiole(value = Parts)]
    Dogs(#[fiole(codec = OrderedU32)] u32, #[fiole(codec = Dog)] Dog) = 4,
}

/// The parts of a dog.
#[derive(Debug, Clone, PartialEq, Eq, Fiole)]
#[repr(u8)]
enum Dog {
    /// Its name.
    #[fiole(value = Str)]
    Name = 0,
    /// What it ate, by when.
    #[fiole(value = Str)]
    Meals(#[fiole(codec = OrderedI64)] i64) = 1,
}

/// The parts of the task queue.
/// They're tagged by name, to read well in a raw dump.
#[derive(Debug, Clone, PartialEq, Eq, Fiole)]
#[fiole(rename_all = "snake_case", tag = Terminated<Str>)]
enum Queue {
    /// The version of the queue. It's a single row, tagged "version\0".
    #[fiole(value = Text<u32>)]
    Version,
    /// The tasks waiting to run, tagged "enqueued\0".
    #[fiole(value = Str)]
    Enqueued(#[fiole(codec = TaskId)] TaskId),
    /// The tasks that failed, by when they failed.
    /// They're tagged "failed_tasks\0".
    #[fiole(value = Str, rename = "failed_tasks")]
    Failed(
        #[fiole(codec = OrderedI64)] i64,
        #[fiole(codec = TaskId)] TaskId,
    ),
}

/// An enum that's only a codec.
/// Its tags are written on two bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Fiole)]
#[fiole(tag = U16<BigEndian>)]
enum Event {
    Drooled = 0,
    Pooped = 1,
    BellyShaved = 2,
}

fn setup() -> (tempfile::TempDir, Database, Keyspace<Main, Parts, Root>) {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::builder(dir.path()).unwrap();
    let main = Main::keyspace(&db, "main", KeyspaceCreateOptions::default).unwrap();
    (dir, db, main)
}

#[test]
fn each_variant_gives_a_typed_part() {
    let _: Part<Main, Queue, Parts> = Main::QUEUE;
    let _: Part<Main, OrderedU32, Str> = Main::USERS;
    let _: Part<Main, (OrderedI64, U8), Str> = Main::MEALS;
    let _: Part<Main, Event, Str> = Main::EVENTS;
    let _: Part<Main, (OrderedU32, Dog), Parts> = Main::DOGS;
    let _: Part<Queue, Unit, Text<u32>> = Queue::VERSION;
    let _: Part<Queue, TaskId, Str> = Queue::ENQUEUED;
    let _: Part<Queue, (OrderedI64, TaskId), Str> = Queue::FAILED;
}

#[test]
fn parts_write_their_keys_after_their_tags() {
    let (_dir, db, main) = setup();
    let queue = main.part(Main::QUEUE).unwrap();
    let mut wtxn = db.write_tx().unwrap();
    let version = queue.part(Queue::VERSION).unwrap();
    version.insert(&mut wtxn, &(), &3).unwrap();
    let enqueued = queue.part(Queue::ENQUEUED).unwrap();
    enqueued
        .insert(&mut wtxn, &TaskId { id: 42 }, "shave the belly")
        .unwrap();
    let failed = queue.part(Queue::FAILED).unwrap();
    failed
        .insert(&mut wtxn, &(1700, TaskId { id: 7 }), "the bowl was empty")
        .unwrap();
    let users = main.part(Main::USERS).unwrap();
    users.insert(&mut wtxn, &1, "kefir").unwrap();
    let meals = main.part(Main::MEALS).unwrap();
    meals.insert(&mut wtxn, &(1800, 2), "kibble").unwrap();
    let events = main.part(Main::EVENTS).unwrap();
    events
        .insert(&mut wtxn, &Event::Pooped, "on the carpet")
        .unwrap();

    let raw_keys: Vec<Vec<u8>> = main
        .iter(&wtxn)
        .map(|guard| guard.raw_key().unwrap().to_vec())
        .collect();
    assert_eq!(
        raw_keys,
        [
            // The names of the parts of `Queue` sort alphabetically
            &b"\x00enqueued\0\x00\x00\x00\x2a"[..],
            b"\x00failed_tasks\0\x80\0\0\0\0\0\x06\xa4\x00\x00\x00\x07",
            b"\x00version\0",
            &[0x01, 0x00, 0x00, 0x00, 0x01],
            &[0x02, 0x80, 0, 0, 0, 0, 0, 0x07, 0x08, 0x02],
            &[0x03, 0x00, 0x01],
        ]
    );
}

#[test]
fn the_root_decodes_every_key_into_the_enum() {
    let (_dir, db, main) = setup();
    let queue = main.part(Main::QUEUE).unwrap();
    let mut wtxn = db.write_tx().unwrap();
    queue
        .part(Queue::VERSION)
        .unwrap()
        .insert(&mut wtxn, &(), &3)
        .unwrap();
    let failed = queue.part(Queue::FAILED).unwrap();
    failed
        .insert(&mut wtxn, &(1700, TaskId { id: 7 }), "the bowl was empty")
        .unwrap();
    let meals = main.part(Main::MEALS).unwrap();
    meals.insert(&mut wtxn, &(1800, 2), "kibble").unwrap();
    let events = main.part(Main::EVENTS).unwrap();
    events
        .insert(&mut wtxn, &Event::BellyShaved, "it's smooth")
        .unwrap();

    let keys: Vec<Main> = main
        .iter(&wtxn)
        .map(|guard| {
            let raw = guard.raw_key().unwrap();
            main.decode_key(raw).unwrap().unwrap()
        })
        .collect();
    assert_eq!(
        keys,
        [
            Main::Queue(Queue::Failed(1700, TaskId { id: 7 })),
            Main::Queue(Queue::Version),
            Main::Meals { at: 1800, bowl: 2 },
            Main::Events(Event::BellyShaved),
        ]
    );
}

#[test]
fn parts_only_see_their_own_keys() {
    let (_dir, db, main) = setup();
    let users = main.part(Main::USERS).unwrap();
    let queue = main.part(Main::QUEUE).unwrap();
    let enqueued = queue.part(Queue::ENQUEUED).unwrap();
    let mut wtxn = db.write_tx().unwrap();
    users.insert(&mut wtxn, &1, "kefir").unwrap();
    enqueued
        .insert(&mut wtxn, &TaskId { id: 1 }, "drool")
        .unwrap();

    assert_eq!(users.get(&wtxn, &1).unwrap().as_deref(), Some("kefir"));
    assert_eq!(users.len(&wtxn).unwrap(), 1);
    assert_eq!(enqueued.len(&wtxn).unwrap(), 1);
    assert!(queue.part(Queue::FAILED).unwrap().is_empty(&wtxn).unwrap());
}

#[test]
fn a_part_keyed_by_several_fields_can_be_prefixed() {
    let (_dir, db, main) = setup();
    let meals = main.part(Main::MEALS).unwrap();
    let mut wtxn = db.write_tx().unwrap();
    for (at, bowl) in [(1800, 1), (1800, 2), (1900, 1)] {
        meals.insert(&mut wtxn, &(at, bowl), "kibble").unwrap();
    }

    let at_1800 = meals.prefixed(&1800).unwrap();
    let bowls: Vec<u8> = at_1800
        .iter(&wtxn)
        .map(|guard| guard.key().unwrap())
        .collect();
    assert_eq!(bowls, [1, 2]);
}

/// Variants whose names are harder to convert.
#[derive(Fiole)]
#[allow(clippy::upper_case_acronyms)]
enum Names {
    #[fiole(value = Str)]
    HTTPServer = 0,
    #[fiole(value = Str)]
    UserId = 1,
    #[fiole(value = Str)]
    Version2 = 2,
}

#[test]
fn the_consts_are_named_in_screaming_snake_case() {
    let _: Part<Names, Unit, Str> = Names::HTTP_SERVER;
    let _: Part<Names, Unit, Str> = Names::USER_ID;
    let _: Part<Names, Unit, Str> = Names::VERSION_2;
}

#[test]
fn a_part_split_further_after_a_field() {
    let (_dir, db, main) = setup();
    let dogs = main.part(Main::DOGS).unwrap();
    let kefir = dogs.prefixed(&1).unwrap();
    let mut wtxn = db.write_tx().unwrap();
    kefir
        .part(Dog::NAME)
        .unwrap()
        .insert(&mut wtxn, &(), "kefir")
        .unwrap();
    let meals = kefir.part(Dog::MEALS).unwrap();
    meals.insert(&mut wtxn, &1800, "kibble").unwrap();

    let raw_keys: Vec<Vec<u8>> = main
        .iter(&wtxn)
        .map(|guard| guard.raw_key().unwrap().to_vec())
        .collect();
    assert_eq!(
        raw_keys,
        [
            &[0x04, 0x00, 0x00, 0x00, 0x01, 0x00][..],
            &[
                0x04, 0x00, 0x00, 0x00, 0x01, 0x01, 0x80, 0, 0, 0, 0, 0, 0x07, 0x08
            ],
        ]
    );
    let keys: Vec<Main> = main
        .iter(&wtxn)
        .map(|guard| main.decode_key(guard.raw_key().unwrap()).unwrap().unwrap())
        .collect();
    assert_eq!(
        keys,
        [Main::Dogs(1, Dog::Name), Main::Dogs(1, Dog::Meals(1800))]
    );
}
