-- Schema version 7 (M7.0.7b, D146 amended): the backend's digest of a node's key material at its last decode (hex),
-- which every write that encrypts to the node's keys expects. Rows from before have none until the node is decoded
-- again (a listing, an event, `signatures check`); a write is not checked against a node without one.
ALTER TABLE remote ADD COLUMN key_material TEXT NULL;
