-- Store review flag: lets one account skip TOTP/email 2FA on login, for the
-- Play Console reviewer credentials. No application code path ever writes
-- this column - it can only be set with a manual DB edit, so it can't be
-- flipped through any API bug or admin endpoint.
ALTER TABLE "User" ADD COLUMN "reviewBypass2fa" BOOLEAN NOT NULL DEFAULT false;