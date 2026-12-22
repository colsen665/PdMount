-- Schema version 8 (D151): the revision a file without a remote node still reads its content from, a file the
-- conflict rule kept for re-creation while its content was the drive's (docs/design/10-multi-device-conflicts.md
-- §10.5), so a restart does not load it as an empty staged file. Rows from before have none.
ALTER TABLE inodes ADD COLUMN content_link TEXT NULL;
ALTER TABLE inodes ADD COLUMN content_rev TEXT NULL;
