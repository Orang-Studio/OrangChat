import type { Channel, Message, Server, User } from './types.js';

export class OrangChatApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
    this.name = 'OrangChatApiError';
  }
}

export class Rest {
  constructor(
    private readonly baseUrl: string,
    private readonly token: string,
  ) {}

  async request<T>(method: string, path: string, body?: unknown): Promise<T> {
    const res = await fetch(`${this.baseUrl}${path}`, {
      method,
      headers: {
        Authorization: `Bot ${this.token}`,
        ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });

    if (!res.ok) {
      const text = await res.text().catch(() => '');
      let message = text || res.statusText;
      try {
        const parsed = JSON.parse(text) as { error?: string };
        if (parsed.error) message = parsed.error;
      } catch {
      }
      throw new OrangChatApiError(res.status, message);
    }

    if (res.status === 204) return undefined as T;
    return (await res.json()) as T;
  }

  me(): Promise<User> {
    return this.request<User>('GET', '/bot/me');
  }

  servers(): Promise<Server[]> {
    return this.request<Server[]>('GET', '/servers');
  }

  channel(channelId: string): Promise<Channel> {
    return this.request<Channel>('GET', `/channels/${channelId}`);
  }

  sendMessage(
    channelId: string,
    content: string,
    options: { replyToId?: string; attachmentIds?: string[] } = {},
  ): Promise<Message> {
    return this.request<Message>('POST', `/channels/${channelId}/messages`, {
      content,
      replyToId: options.replyToId,
      attachmentIds: options.attachmentIds,
    });
  }

  history(channelId: string, options: { before?: string; limit?: number } = {}): Promise<{
    items: Message[];
    nextCursor: string | null;
  }> {
    const params = new URLSearchParams();
    if (options.before) params.set('before', options.before);
    if (options.limit) params.set('limit', String(options.limit));
    const query = params.toString();
    return this.request('GET', `/channels/${channelId}/messages${query ? `?${query}` : ''}`);
  }
}