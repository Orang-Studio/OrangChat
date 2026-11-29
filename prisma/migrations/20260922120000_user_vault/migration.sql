-- Account-wide storage key and the per-user encrypted vault it protects.
-- The server holds the key only wrapped to each device and the vault only as
-- ciphertext; clients sign every wrap so a key minted by anyone else is refused.
--
-- Additive: new tables only, so it can be applied ahead of the deploy.

CREATE TABLE IF NOT EXISTS "StorageKeyEnvelope" (
    "deviceId"     TEXT NOT NULL,
    "userId"       TEXT NOT NULL,
    "keyId"        TEXT NOT NULL,
    "createdBy"    TEXT NOT NULL,
    "ephemeralPub" TEXT NOT NULL,
    "wrapNonce"    TEXT NOT NULL,
    "wrapped"      TEXT NOT NULL,
    "signature"    TEXT NOT NULL,
    "createdAt"    TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "StorageKeyEnvelope_pkey" PRIMARY KEY ("deviceId")
);

CREATE INDEX IF NOT EXISTS "StorageKeyEnvelope_userId_idx" ON "StorageKeyEnvelope" ("userId");

ALTER TABLE "StorageKeyEnvelope"
    ADD CONSTRAINT "StorageKeyEnvelope_userId_fkey" FOREIGN KEY ("userId")
    REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE;

ALTER TABLE "StorageKeyEnvelope"
    ADD CONSTRAINT "StorageKeyEnvelope_deviceId_fkey" FOREIGN KEY ("deviceId")
    REFERENCES "Device" ("id") ON DELETE CASCADE ON UPDATE CASCADE;

CREATE TABLE IF NOT EXISTS "UserVault" (
    "userId"    TEXT NOT NULL,
    "name"      TEXT NOT NULL,
    "keyId"     TEXT NOT NULL,
    "data"      TEXT NOT NULL,
    "version"   INTEGER NOT NULL DEFAULT 1,
    "updatedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "UserVault_pkey" PRIMARY KEY ("userId", "name")
);

ALTER TABLE "UserVault"
    ADD CONSTRAINT "UserVault_userId_fkey" FOREIGN KEY ("userId")
    REFERENCES "User" ("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- Sealed uploads a vault entry points at: kept out of the 24-hour sweep and
-- out of reach of a message send until the owner lets go of them.
ALTER TABLE "PendingAttachment" ADD COLUMN IF NOT EXISTS "vault" BOOLEAN NOT NULL DEFAULT false;