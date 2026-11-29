import type {
  AuthResult,
  LoginInput,
  SelfUser,
  SignupInput,
  UpdateProfileInput,
} from '@orangchat/shared';
import { api } from '../../lib/api';
import type { RequestChallenge } from './webauthn';

export interface LoginChallenge {
  email2faRequired?: boolean;
  loginToken?: string;
  passkeyRequired?: boolean;
  challenge?: RequestChallenge;
  ceremonyToken?: string;
  user?: AuthResult['user'];
  tokens?: AuthResult['tokens'];
}

export const login = (input: LoginInput & { skipPasskey?: boolean; lostAuthenticator?: boolean }) =>
  api<LoginChallenge>('/auth/login', { method: 'POST', json: input });

export const passkeyStart = () =>
  api<{ challenge: RequestChallenge; ceremonyToken: string }>('/auth/passkey/start', {
    method: 'POST',
  });

export const passkeyFinish = (ceremonyToken: string, response: unknown) =>
  api<AuthResult>('/auth/passkey/finish', {
    method: 'POST',
    json: { ceremonyToken, response },
  });

export const verifyEmailCode = (loginToken: string, code: string) =>
  api<AuthResult>('/auth/login/email-2fa', { method: 'POST', json: { loginToken, code } });

export const verifyOAuthTotp = (
  token: string,
  code: string,
  options?: { lostAuthenticator?: boolean },
) =>
  api<LoginChallenge>('/auth/oauth/2fa', {
    method: 'POST',
    json: {
      token,
      code,
      lostAuthenticator: options?.lostAuthenticator ?? false,
    },
  });

export const resendEmailCode = (loginToken: string) =>
  api<{ ok: boolean }>('/auth/login/email-2fa/resend', {
    method: 'POST',
    json: { loginToken },
  });

export interface QrStartInput {
  ikSigPub?: string;
  ikDhPub?: string;
  deviceName?: string;
  platform?: 'web' | 'android' | 'desktop';
}

export interface QrStartResponse {
  token: string;
  expiresIn: number;
  transferId?: string | null;
}

export interface QrScanE2eePending {
  transferId: string;
  ikSigPub: string;
  ikDhPub: string;
  deviceName?: string | null;
  platform?: 'web' | 'android' | 'desktop' | null;
  logHead?: { seq: number; entryHash: string } | null;
}

export interface QrScanResponse {
  ok: boolean;
  userAgent?: string | null;
  ip?: string | null;
  e2ee?: QrScanE2eePending | null;
}

export interface QrApproveE2eePayload {
  transferId: string;
  authorizedBy: string;
  authorizationSig: string;
  log: {
    payload: string;
    prevHash: string | null;
    entryHash: string;
    signature: string;
  };
  encryptedBundle: string;
  ephemeralPub?: string;
}

export interface QrPollE2eeTransfer {
  transferId: string;
  grant: string;
  authorizedBy: string;
  authorizationSig: string;
  log: {
    payload: string;
    prevHash: string | null;
    entryHash: string;
    signature: string;
  };
  ephemeralPub?: string | null;
  approverIkDhPub?: string | null;
}

export interface QrPollResponse {
  status: 'pending' | 'scanned' | 'approved' | 'expired';
  session?: AuthResult;
  e2eeTransfer?: QrPollE2eeTransfer | null;
}

export const qrStart = (input?: QrStartInput) =>
  api<QrStartResponse>('/auth/qr/start', {
    method: 'POST',
    ...(input ? { json: input } : {}),
  });

export const qrPoll = (token: string) =>
  api<QrPollResponse>(`/auth/qr/poll?token=${encodeURIComponent(token)}`);

export const qrScan = (token: string) =>
  api<QrScanResponse>('/auth/qr/scan', { method: 'POST', json: { token } });

export const qrApprove = (token: string, e2ee?: QrApproveE2eePayload) =>
  api<{ ok: boolean }>('/auth/qr/approve', {
    method: 'POST',
    json: e2ee ? { token, e2ee } : { token },
  });

export const signup = (input: SignupInput) =>
  api<AuthResult>('/auth/signup', { method: 'POST', json: input });

export const resendVerification = (email: string) =>
  api<{ ok: boolean }>('/auth/verify-email/resend', { method: 'POST', json: { email } });

export const updateProfile = (input: UpdateProfileInput) =>
  api<SelfUser>('/auth/me', { method: 'PATCH', json: input });

export interface OAuthProviderInfo {
  id: string;
  name?: string;
  label?: string;
  configured?: boolean;
  enabled?: boolean;
  note?: string | null;
}

export const getOAuthProviders = async (): Promise<OAuthProviderInfo[]> => {
  const res = await api<OAuthProviderInfo[] | { providers: OAuthProviderInfo[] }>(
    '/auth/oauth/providers',
  );
  return Array.isArray(res) ? res : (res.providers ?? []);
};

export type TwoFactorApprovalPayload =
  | { identifier: string; password: string }
  | { oauth2fa: string };

export interface TwoFactorApprovalStart {
  approvalId: string;
  pollToken: string;
  code: string;
  expiresAt?: string;
  expiresIn?: number;
}

export interface TwoFactorApprovalStatus {
  status: 'pending' | 'approved' | 'denied' | 'expired';
  user?: AuthResult['user'];
  tokens?: AuthResult['tokens'];
  session?: AuthResult;
  email2faRequired?: boolean;
  loginToken?: string;
}

export const requestTwoFactorApproval = (payload: TwoFactorApprovalPayload) =>
  api<TwoFactorApprovalStart>('/auth/2fa/approval/request', {
    method: 'POST',
    json: payload,
  });

export const pollTwoFactorApproval = (approvalId: string, pollToken: string) =>
  api<TwoFactorApprovalStatus>(
    `/auth/2fa/approval/${encodeURIComponent(approvalId)}/status?pollToken=${encodeURIComponent(pollToken)}`,
  );