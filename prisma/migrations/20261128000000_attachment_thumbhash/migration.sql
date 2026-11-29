-- Add ThumbHash placeholder column to PendingAttachment
ALTER TABLE "PendingAttachment" ADD COLUMN IF NOT EXISTS "thumbhash" TEXT;