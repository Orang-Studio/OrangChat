import { useQuery } from "@tanstack/react-query";
import { getUserProfile } from "./api";

export const profileKey = (userId: string) => ["profile", userId] as const;

export function useUserProfile(userId: string | undefined, enabled: boolean) {
  return useQuery({
    queryKey: profileKey(userId ?? ""),
    queryFn: ({ signal }) => getUserProfile(userId!, signal),
    enabled: Boolean(userId) && enabled,
    staleTime: 60_000,
  });
}