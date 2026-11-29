import { useMemo } from "react";
import { useQuery, type QueryClient } from "@tanstack/react-query";
import type { User } from "@orangchat/shared";
import { listBlockedUsers } from "./api";

export const blockedKey = ["blocks"] as const;

export function useBlockedUsers() {
  return useQuery({ queryKey: blockedKey, queryFn: listBlockedUsers, staleTime: 5 * 60_000 });
}

export function useBlockedIds(): Set<string> {
  const { data } = useBlockedUsers();
  return useMemo(() => new Set((data ?? []).map((u) => u.id)), [data]);
}

export function addBlockedToCache(client: QueryClient, user: User) {
  client.setQueryData<User[]>(blockedKey, (prev) =>
    prev?.some((u) => u.id === user.id) ? prev : [...(prev ?? []), user],
  );
}

export function removeBlockedFromCache(client: QueryClient, userId: string) {
  client.setQueryData<User[]>(blockedKey, (prev) => prev?.filter((u) => u.id !== userId));
}