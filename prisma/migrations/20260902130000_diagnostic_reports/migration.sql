-- Crash and "something is wrong" reports sent from the app. The reporter is
-- nullable on purpose: a crash on the login screen has no signed-in user, and
-- those are exactly the reports worth keeping.
CREATE TABLE "DiagnosticReport" (
    "id" TEXT NOT NULL,
    "userId" TEXT,
    "kind" TEXT NOT NULL,
    "message" TEXT NOT NULL,
    "stackTrace" TEXT,
    "details" TEXT,
    "appVersion" TEXT NOT NULL,
    "osVersion" TEXT NOT NULL,
    "deviceModel" TEXT NOT NULL,
    "screenshotUrl" TEXT,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "DiagnosticReport_pkey" PRIMARY KEY ("id")
);

-- Triage reads newest-first, optionally narrowed to crashes.
CREATE INDEX "DiagnosticReport_createdAt_idx" ON "DiagnosticReport"("createdAt");
CREATE INDEX "DiagnosticReport_kind_createdAt_idx" ON "DiagnosticReport"("kind", "createdAt");

ALTER TABLE "DiagnosticReport" ADD CONSTRAINT "DiagnosticReport_userId_fkey"
    FOREIGN KEY ("userId") REFERENCES "User"("id") ON DELETE SET NULL ON UPDATE CASCADE;