CREATE TABLE connection_route_approvals (
    connection_id TEXT NOT NULL REFERENCES connections(id),
    revision INTEGER NOT NULL CHECK(revision > 0),
    config_revision INTEGER NOT NULL CHECK(config_revision > 0),
    route_json TEXT NOT NULL CHECK(json_valid(route_json)),
    plaintext TEXT NOT NULL CHECK(plaintext IN ('Denied','BodyOnly','DedicatedKeyAndBody')),
    PRIMARY KEY(connection_id, revision)
) STRICT;
CREATE TABLE route_approval_receipts (
    command_id TEXT PRIMARY KEY,
    review_id TEXT NOT NULL,
    connection_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    plaintext TEXT NOT NULL CHECK(plaintext IN ('Denied','BodyOnly','DedicatedKeyAndBody')),
    FOREIGN KEY(connection_id, revision) REFERENCES connection_route_approvals(connection_id, revision)
) STRICT;
