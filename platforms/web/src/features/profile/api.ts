import type { Server, User } from "@orangchat/shared";
import { api } from "../../lib/api";

export type ProfileRelation =
  | "self"
  | "friend"
  | "incoming"
  | "outgoing"
  | "blocked"
  | "none";

export interface UserProfile {
  user: User;
  relation: ProfileRelation;
  blocking: boolean;
  blockedBy: boolean;
  mutualFriends: User[];
  mutualServers: Server[];
}

export const getUserProfile = (userId: string, signal?: AbortSignal) =>
  api<UserProfile>(`/users/${userId}/profile`, { signal });