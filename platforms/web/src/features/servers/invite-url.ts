const APP_HOSTS = ["chat.oranges.lt"];

const INVITE_PATH = /^\/invite\/([A-Za-z0-9_-]{1,32})\/?$/;

export function inviteUrl(code: string): string {
  return `${window.location.origin}/invite/${encodeURIComponent(code)}`;
}

function isAppHost(host: string): boolean {
  const bare = host.toLowerCase().replace(/^www\./, "");
  return bare === window.location.hostname.toLowerCase() || APP_HOSTS.includes(bare);
}

export function parseInviteUrl(url: URL): string | null {
  if (!isAppHost(url.hostname)) return null;
  return INVITE_PATH.exec(url.pathname)?.[1] ?? null;
}

export function parseInviteInput(input: string): string | null {
  const trimmed = input.trim();
  if (!trimmed) return null;
  try {
    return parseInviteUrl(new URL(trimmed));
  } catch {
    return /^[A-Za-z0-9_-]{1,32}$/.test(trimmed) ? trimmed : null;
  }
}

const PENDING_KEY = "orangchat:pending-invite";

export function setPendingInvite(code: string): void {
  try {
    sessionStorage.setItem(PENDING_KEY, code);
  } catch {
  }
}

export function takePendingInvite(): string | null {
  try {
    const code = sessionStorage.getItem(PENDING_KEY);
    if (code) sessionStorage.removeItem(PENDING_KEY);
    return code;
  } catch {
    return null;
  }
}