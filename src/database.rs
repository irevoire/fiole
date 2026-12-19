use std::{fmt, marker::PhantomData, path::Path};

use byteview::StrView;
use fjall::{DatabaseStats, DurabilityLevel, KeyspaceCreateOptions, OptimisticTxDatabase, Slice};

use crate::{Keyspace, Root, Rtxn, Wtxn};

/// Wrapper around a [`fjall::OptimisticTxDatabase`].
///
/// Cloning it is cheap: all the clones are handles to the same database.
#[derive(Clone)]
pub struct Database {
    inner: OptimisticTxDatabase,
}

impl fmt::Debug for Database {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = self.inner.list_keyspace_names();
        let keyspaces: Vec<&str> = names.iter().map(|name| &**name).collect();
        f.debug_struct("Database")
            .field("keyspaces", &keyspaces)
            .finish_non_exhaustive()
    }
}

impl Database {
    /// Create a new database. In the future it should return a [`fjall::DatabaseBuilder`].
    #[inline]
    pub fn builder(path: impl AsRef<Path>) -> Result<Self, fjall::Error> {
        Ok(Self {
            inner: OptimisticTxDatabase::builder(path).open()?,
        })
    }

    /// Starts a new writeable transaction.
    ///
    /// ```
    /// use fiole::{Database, KeyspaceCreateOptions};
    /// use fiole::codec::Str;
    ///
    /// let folder = tempfile::tempdir().unwrap();
    /// let db = Database::builder(folder.path()).unwrap();
    /// let ks = db.keyspace::<Str, Str>("my_items", KeyspaceCreateOptions::default).unwrap();
    ///
    /// let mut wtxn = db.write_tx().unwrap();
    /// ks.insert(&mut wtxn, "Hello", "World").unwrap();
    /// wtxn.commit().unwrap().unwrap();
    /// ```
    #[inline]
    pub fn write_tx(&self) -> Result<Wtxn, fjall::Error> {
        Ok(Wtxn::new(self.inner.write_tx()?))
    }

    /// Starts a new read-only transaction (a.k.a. [`fjall::Snapshot`]).
    ///
    /// ```
    /// use fiole::{Database, KeyspaceCreateOptions};
    /// use fiole::codec::Str;
    ///
    /// let folder = tempfile::tempdir().unwrap();
    /// let db = Database::builder(folder.path()).unwrap();
    /// let ks = db.keyspace::<Str, Str>("my_items", KeyspaceCreateOptions::default).unwrap();
    ///
    /// let mut rtxn = db.read_tx();
    /// let ret = ks.get(&rtxn, "Hello").unwrap();
    /// assert_eq!(ret, None);
    /// ```
    #[inline]
    pub fn read_tx(&self) -> Rtxn {
        Rtxn::new(self.inner.read_tx())
    }

    /// Flushes the active write-ahead log. The durability depends on the [`DurabilityLevel`] used.
    ///
    /// Persisting only affects durability, NOT consistency! Even without flushing data is crash-safe.
    #[inline]
    pub fn persist(&self, mode: DurabilityLevel) -> Result<(), fjall::Error> {
        self.inner.persist(mode)
    }

    /// Creates or opens a keyspace.
    ///
    /// If the keyspace does not yet exist, it will be created configured with `create_options`.
    /// Otherwise simply a handle to the existing keyspace will be returned.
    ///
    /// Keyspace names can be up to 255 characters long and can not be empty.
    ///
    /// The keyspace must be typed with a [`crate::codec`].
    ///
    /// The returned keyspace is the [`Root`] of the fjall keyspace, with an
    /// empty prefix. See [the prefixes section](Keyspace#prefixes) to split it.
    ///
    /// ```
    /// use fiole::{Database, KeyspaceCreateOptions};
    /// use fiole::codec::Str;
    ///
    /// let folder = tempfile::tempdir().unwrap();
    /// let db = Database::builder(folder.path()).unwrap();
    /// let ks = db.keyspace::<Str, Str>("my_items", KeyspaceCreateOptions::default).unwrap();
    /// ```
    ///
    /// # Errors
    ///
    /// Returns error, if an IO error occurred.
    ///
    /// # Panics
    ///
    /// Panics if the keyspace name is invalid.
    #[inline]
    pub fn keyspace<Key, Value>(
        &self,
        name: &str,
        create_options: impl FnOnce() -> KeyspaceCreateOptions,
    ) -> Result<Keyspace<Key, Value, Root>, fjall::Error> {
        Ok(Keyspace {
            inner: self.inner.keyspace(name, create_options)?,
            prefix: Slice::empty(),
            marker: PhantomData,
        })
    }

    /// Returns the number of keyspaces.
    #[inline]
    pub fn keyspace_count(&self) -> usize {
        self.inner.keyspace_count()
    }

    /// Gets a list of all keyspace names in the database.
    ///
    ///
    /// ```
    /// # use fiole::{Database, KeyspaceCreateOptions, codec::Str};
    /// use fiole::byteview::StrView;
    ///
    /// # let folder = tempfile::tempdir().unwrap();
    /// # let db = Database::builder(folder.path()).unwrap();
    /// db.keyspace::<Str, Str>("hello", KeyspaceCreateOptions::default).unwrap();
    ///
    /// let names: Vec<StrView> = db.list_keyspace_names();
    /// assert_eq!(&*names[0], "hello");
    /// ```
    #[inline]
    pub fn list_keyspace_names(&self) -> Vec<StrView> {
        self.inner.list_keyspace_names()
    }

    /// Returns `true` if the keyspace with the given name exists.
    #[inline]
    pub fn keyspace_exists(&self, name: &str) -> bool {
        self.inner.keyspace_exists(name)
    }

    /// Returns runtime statistics and the disk usage of the database.
    ///
    /// See [`fjall::DatabaseStats`] for everything it measures.
    ///
    /// ```
    /// # use fiole::{Database, KeyspaceCreateOptions, codec::Str};
    /// #
    /// # let folder = tempfile::tempdir().unwrap();
    /// let db = Database::builder(folder.path()).unwrap();
    /// let stats = db.stats();
    /// println!("{} bytes in memtables", stats.write_buffer_size());
    /// println!("{} write-ahead log fragments", stats.wal_count());
    /// println!("{} bytes on disk", stats.disk_space().unwrap());
    /// ```
    #[inline]
    pub fn stats(&self) -> DatabaseStats<'_> {
        self.inner.stats()
    }
}

#[cfg(test)]
mod test {
    use crate::{Database, KeyspaceCreateOptions, codec::Str};

    #[test]
    fn clones_share_the_same_database() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::builder(dir.path()).unwrap();
        let clone = db.clone();

        let ks = db
            .keyspace::<Str, Str>("hello", KeyspaceCreateOptions::default)
            .unwrap();
        let mut wtxn = db.write_tx().unwrap();
        ks.insert(&mut wtxn, "hello", "world").unwrap();
        wtxn.commit().unwrap().unwrap();

        let ks = clone
            .keyspace::<Str, Str>("hello", KeyspaceCreateOptions::default)
            .unwrap();
        let rtxn = clone.read_tx();
        assert_eq!(ks.get(&rtxn, "hello").unwrap().as_deref(), Some("world"));
    }

    #[test]
    fn debug() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::builder(dir.path()).unwrap();
        assert_eq!(format!("{db:?}"), r#"Database { keyspaces: [], .. }"#);

        db.keyspace::<Str, Str>("hello", KeyspaceCreateOptions::default)
            .unwrap();
        assert_eq!(
            format!("{db:?}"),
            r#"Database { keyspaces: ["hello"], .. }"#
        );
    }
}
