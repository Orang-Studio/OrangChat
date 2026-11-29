import { useAuthStore } from "../../stores/auth";
import { refreshSession } from "../auth/session";
import { clientVersionHeaders } from "../updates/clientVersion";

export type UploadKind =
  | "avatar"
  | "banner"
  | "server-icon"
  | "group-icon"
  | "chat-background"
  | "emoji"
  | "app-icon"
  | "diagnostic";

async function sendUpload(file: File, kind: UploadKind, allowRefresh: boolean): Promise<string> {
  const token = useAuthStore.getState().accessToken;
  const headers: Record<string, string> = { ...clientVersionHeaders() };
  if (token) headers["Authorization"] = `Bearer ${token}`;

  const body = new FormData();
  body.append("file", file);

  const res = await fetch(`/api/uploads/image?kind=${encodeURIComponent(kind)}`, {
    method: "POST",
    headers,
    credentials: "include",
    body,
  });

  if (res.status === 401 && allowRefresh && (await refreshSession())) {
    return sendUpload(file, kind, false);
  }

  if (!res.ok) {
    let message = res.statusText || `Upload failed (${res.status})`;
    try {
      const data = (await res.json()) as { message?: string; error?: string };
      message = data.message ?? data.error ?? message;
    } catch {
      // keep status text
    }
    throw new Error(message);
  }

  const data = (await res.json()) as { url: string };
  return data.url;
}

export function uploadImage(file: File, kind: UploadKind = "avatar"): Promise<string> {
  return sendUpload(file, kind, true);
}