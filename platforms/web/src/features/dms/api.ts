import type { Conversation } from '@orangchat/shared';
import { api } from '../../lib/api';
import { decryptMessage } from '../e2ee/decrypt';

async function hydrateConversation(conversation: Conversation): Promise<Conversation> {
  return {
    ...conversation,
    latestMessage: conversation.latestMessage
      ? await decryptMessage(conversation.id, conversation.latestMessage)
      : null,
  };
}

export async function listConversations(): Promise<Conversation[]> {
  const conversations = await api<Conversation[]>('/dms');
  return Promise.all(conversations.map(hydrateConversation));
}

export async function createDm(userIds: string[]): Promise<Conversation> {
  return hydrateConversation(
    await api<Conversation>('/dms', { method: 'POST', json: { userIds } }),
  );
}

export async function addDmParticipants(
  channelId: string,
  userIds: string[],
): Promise<Conversation> {
  return hydrateConversation(
    await api<Conversation>(`/dms/${channelId}/participants`, {
      method: 'POST',
      json: { userIds },
    }),
  );
}

export const leaveDm = (channelId: string) =>
  api<{ status: 'left' | 'closed' }>(`/dms/${channelId}`, { method: 'DELETE' });