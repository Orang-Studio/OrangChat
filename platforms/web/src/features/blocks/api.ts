import type { User } from "@orangchat/shared";
import { api } from "../../lib/api";

export const listBlockedUsers = () =>
  api<{ items: User[] }>("/users/blocks").then((r) => r.items);

export const blockUser = (userId: string) =>
  api<{ user: User }>(`/users/${userId}/block`, { method: "POST" }).then((r) => r.user);

export const unblockUser = (userId: string) =>
  api<void>(`/users/${userId}/block`, { method: "DELETE" });