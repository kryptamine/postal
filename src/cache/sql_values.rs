//! The domain's ids as `SQLite` values, so `rusqlite` is named only in the Cache.

use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};

use crate::{
    domain::address::Address, domain::attachment::Attachments, domain::body_key::BodyKey,
    domain::folder_name::FolderName, domain::label_folder::LabelFolder, domain::labels::Labels,
    domain::root_id::RootId, domain::thread_id::ThreadId, domain::uid::Uid,
};

impl ToSql for Uid {
    fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
        to.assign_int(self.get().into())
    }
}

impl FromSql for Uid {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        u32::column_result(value).map(Self::new)
    }
}

/// `SQLite` has no unsigned 64-bit integer: the bits are kept as an `i64`.
impl ToSql for ThreadId {
    fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
        to.assign_int(self.get().cast_signed())
    }
}

impl FromSql for ThreadId {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        i64::column_result(value).map(|id| Self::new(id.cast_unsigned()))
    }
}

/// Kept as an `i64`, as `ThreadId` is.
impl ToSql for RootId {
    fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
        to.assign_int(self.get().cast_signed())
    }
}

impl FromSql for RootId {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        i64::column_result(value).map(|id| Self::new(id.cast_unsigned()))
    }
}

impl ToSql for BodyKey {
    fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
        to.assign_int(self.get())
    }
}

impl FromSql for BodyKey {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        i64::column_result(value).map(Self::from_stored)
    }
}

impl ToSql for FolderName {
    fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
        to.assign_transient_text(self.as_str())
    }
}

impl FromSql for FolderName {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        String::column_result(value).map(Self::from)
    }
}

impl ToSql for LabelFolder {
    fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
        self.folder().to_sql(to)
    }
}

/// Only a Label's Folder is ever written, so another is a broken row.
impl FromSql for LabelFolder {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Self::of(FolderName::column_result(value)?).ok_or(FromSqlError::InvalidType)
    }
}

impl FromSql for Attachments {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let mut attachments = Self::default();
        attachments.stored_mut().push_str(value.as_str()?);
        Ok(attachments)
    }
}

impl FromSql for Labels {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let mut labels = Self::default();
        labels.refill(value.as_str()?);
        Ok(labels)
    }
}

impl ToSql for Address {
    fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
        to.assign_transient_text(self.as_str())
    }
}
