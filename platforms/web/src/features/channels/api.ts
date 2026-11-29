import type { ChannelOverwrite } from "@orangchat/shared";
import { api } from "../../lib/api";

export const listChannelPermissions = (channelId: string) =>
  api<ChannelOverwrite[]>(`/channels/${channelId}/permissions`);

export const putChannelRolePermission = (
  channelId: string,
  roleId: string,
  allow: string,
  deny: string,
) =>
  api<ChannelOverwrite>(`/channels/${channelId}/permissions/${roleId}`, {
    method: "PUT",
    json: { type: "role", allow, deny },
  });

export const deleteChannelRolePermission = (channelId: string, roleId: string) =>
  api<void>(`/channels/${channelId}/permissions/${roleId}?type=role`, {
    method: "DELETE",
  });