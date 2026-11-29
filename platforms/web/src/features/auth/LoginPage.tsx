import { useCallback, useEffect, useRef, useState } from 'react';
import { useForm } from 'react-hook-form';
import { zodResolver } from '@hookform/resolvers/zod';
import { useMutation } from '@tanstack/react-query';
import { Link, useLocation, useNavigate } from 'react-router-dom';
import { KeyRound, Loader2, QrCode, ShieldCheck, Smartphone } from 'lucide-react';
import { z } from 'zod';
import { usernameSchema, type LoginInput } from '@orangchat/shared';
import { AuthLayout } from './AuthLayout';
import { OAuthButtons, OAuthDivider } from './OAuthButtons';
import { OAUTH_POPUP_MESSAGE } from './oauthPopup';
import { QrLogin } from './QrLogin';
import { Recaptcha, type RecaptchaHandle } from './Recaptcha';
import {
  login,
  passkeyFinish,
  passkeyStart,
  pollTwoFactorApproval,
  requestTwoFactorApproval,
  resendEmailCode,
  resendVerification,
  verifyEmailCode,
  verifyOAuthTotp,
  type LoginChallenge,
} from './api';
import {
  autofillSupported,
  passkeyError,
  passkeysSupported,
  usePasskey,
  type RequestChallenge,
} from './webauthn';
import { applySession } from './session';
import { ApiError } from '../../lib/api';
import { Button } from '../../components/ui/Button';
import { TextField } from '../../components/ui/TextField';
import { PasswordField } from '../../components/ui/PasswordField';
import { t } from "../../lib/i18n";

type Step = 'credentials' | 'totp' | 'emailCode' | 'passkey';
type TwoFaMethod = 'authenticator' | 'backup' | 'mobile';

interface MobileApprovalState {
  approvalId: string;
  pollToken: string;
  code: string;
  status: 'pending' | 'denied' | 'expired';
}

const emailCheck = z.string().email();
const loginFormSchema = z.object({
  email: z
    .string()
    .trim()
    .min(1, 'Enter your email or username')
    .refine(
      (value) => {
        if (value.includes('@') && !value.startsWith('@')) {
          return emailCheck.safeParse(value).success;
        }
        const handle = value.startsWith('@') ? value.slice(1).toLowerCase() : value.toLowerCase();
        return usernameSchema.safeParse(handle).success;
      },
      { message: 'Enter a valid email address or username' },
    ),
  password: z.string().min(1, 'Enter your password'),
});

export function oauthErrorMessage(code: string): string {
  switch (code) {
    case 'totp_required':
      return 'This account has two-factor authentication enabled. Sign in with your email and password.';
    case 'oauth_state':
      return 'Sign-in expired. Please try again.';
    case 'oauth_cancelled':
      return 'Sign-in was cancelled.';
    case 'account_locked':
      return "This account is locked down. Lift it from a device that's still signed in.";
    case 'email_unverified':
      return 'Verify your email before signing in. We sent a fresh verification link to your inbox.';
    case 'oauth_not_configured':
      return 'This sign-in provider is not available right now. Sign in with email and password.';
    case 'verification_expired':
      return 'That verification link is invalid or expired. Enter your email below to request a new one.';
    default:
      return 'Sign-in failed. Please try again.';
  }
}

export function LoginPage() {
  const navigate = useNavigate();
  const location = useLocation();
  const from = (location.state as { from?: { pathname: string } } | null)?.from?.pathname ?? '/app';
  const [mode, setMode] = useState<'password' | 'qr'>('password');

  const [step, setStep] = useState<Step>('credentials');
  const [credentials, setCredentials] = useState<
    (LoginInput & { skipPasskey?: boolean; lostAuthenticator?: boolean }) | null
  >(null);
  const [loginToken, setLoginToken] = useState<string | null>(null);
  const [oauth2faToken, setOauth2faToken] = useState<string | null>(null);
  const [passkeyPrompt, setPasskeyPrompt] = useState<{
    challenge: RequestChallenge;
    ceremonyToken: string;
  } | null>(null);
  const passkeyCeremonySpent = useRef(false);
  const [passkeyBusy, setPasskeyBusy] = useState(false);
  const [totpCode, setTotpCode] = useState('');
  const [backupCode, setBackupCode] = useState('');
  const [twoFaMethod, setTwoFaMethod] = useState<TwoFaMethod>('authenticator');
  const [mobileApproval, setMobileApproval] = useState<MobileApprovalState | null>(null);
  const [mobileRequesting, setMobileRequesting] = useState(false);
  const [emailCode, setEmailCode] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [unverifiedEmail, setUnverifiedEmail] = useState<string | null>(null);

  useEffect(() => {
    const params = new URLSearchParams(location.search);
    const oauth2fa = params.get('oauth2fa');
    if (oauth2fa) {
      if (window.opener) {
        window.opener.postMessage(
          { type: OAUTH_POPUP_MESSAGE, ok: false, oauth2fa },
          window.location.origin,
        );
        window.close();
        return;
      }
      setOauth2faToken(oauth2fa);
      setCredentials(null);
      setStep('totp');
      setTwoFaMethod('authenticator');
      setTotpCode('');
      setBackupCode('');
      setMobileApproval(null);
      setError(null);
      setNotice(null);
      return;
    }
    const oauthError = params.get('error');
    if (oauthError) {
      if (window.opener) {
        window.opener.postMessage(
          { type: OAUTH_POPUP_MESSAGE, ok: false, error: oauthError },
          window.location.origin,
        );
        window.close();
        return;
      }
      setError(oauthErrorMessage(oauthError));
      setNotice(null);
      return;
    }
    if (params.get('verified') === '1') {
      setNotice('Your email is verified. You can sign in now.');
      setError(null);
    }
  }, [location.search]);
  const recaptcha = useRef<RecaptchaHandle>(null);
  const loginSubmitBusy = useRef(false);
  const [recaptchaReady, setRecaptchaReady] = useState(false);
  const [recaptchaBusy, setRecaptchaBusy] = useState(false);
  const onCaptchaRequired = useCallback(() => setRecaptchaReady(true), []);

  const {
    register,
    handleSubmit,
    getValues,
    formState: { errors },
  } = useForm<LoginInput>({
    resolver: zodResolver(loginFormSchema),
    defaultValues: { email: '', password: '' },
  });

  const finishPasskey = useCallback(
    async (ceremonyToken: string, response: unknown) => {
      const result = await passkeyFinish(ceremonyToken, response);
      applySession(result.user, result.tokens);
      navigate(from, { replace: true });
    },
    [from, navigate],
  );

  const answerPasskey = async (prompt: Pick<LoginChallenge, 'challenge' | 'ceremonyToken'>) => {
    if (!prompt.challenge || !prompt.ceremonyToken) return;
    if (passkeyCeremonySpent.current && credentials) {
      void submitLogin(credentials);
      return;
    }
    setPasskeyBusy(true);
    setError(null);
    let response: unknown;
    try {
      response = await usePasskey(prompt.challenge);
    } catch (err) {
      setError(passkeyError(err) ?? 'That was cancelled. Try again, or use a different method.');
      setPasskeyBusy(false);
      return;
    }
    passkeyCeremonySpent.current = true;
    try {
      await finishPasskey(prompt.ceremonyToken, response);
    } catch (err) {
      setError(passkeyError(err) ?? 'That passkey was not accepted. Try again or use a different method.');
    } finally {
      setPasskeyBusy(false);
    }
  };

  const signInWithPasskey = async () => {
    setError(null);
    setNotice(null);
    setPasskeyBusy(true);
    try {
      const started = await passkeyStart();
      const response = await usePasskey(started.challenge);
      await finishPasskey(started.ceremonyToken, response);
    } catch (err) {
      const message = passkeyError(err);
      if (message) setError(message);
    } finally {
      setPasskeyBusy(false);
    }
  };

  useEffect(() => {
    let cancelled = false;
    const controller = new AbortController();
    void (async () => {
      if (!(await autofillSupported()) || cancelled) return;
      let started: { challenge: RequestChallenge; ceremonyToken: string };
      try {
        started = await passkeyStart();
      } catch {
        return;
      }
      if (cancelled) return;
      let response: unknown;
      try {
        response = await usePasskey(started.challenge, {
          conditional: true,
          signal: controller.signal,
        });
      } catch {
        return;
      }
      if (cancelled) return;
      try {
        await finishPasskey(started.ceremonyToken, response);
      } catch (err) {
        const message = passkeyError(err);
        if (message && !cancelled) setError(message);
      }
    })();
    return () => {
      cancelled = true;
      controller.abort();
    };
  }, [finishPasskey]);

  const restart = () => {
    setStep('credentials');
    setCredentials(null);
    setLoginToken(null);
    setOauth2faToken(null);
    setPasskeyPrompt(null);
    passkeyCeremonySpent.current = false;
    setTwoFaMethod('authenticator');
    setTotpCode('');
    setBackupCode('');
    setMobileApproval(null);
    setMobileRequesting(false);
    setEmailCode('');
    setError(null);
    setNotice(null);
    setUnverifiedEmail(null);
  };

  useEffect(() => {
    if (step !== 'totp' || twoFaMethod !== 'mobile' || mobileApproval?.status !== 'pending') {
      return;
    }
    let cancelled = false;
    let inFlight = false;
    const poll = async () => {
      if (cancelled || inFlight) return;
      inFlight = true;
      try {
        const res = await pollTwoFactorApproval(mobileApproval.approvalId, mobileApproval.pollToken);
        if (cancelled) return;
        if (res.status === 'approved') {
          const session =
            res.session ?? (res.user && res.tokens ? { user: res.user, tokens: res.tokens } : null);
          if (session) {
            applySession(session.user, session.tokens);
            navigate(from, { replace: true });
            return;
          }
          if (res.email2faRequired && res.loginToken) {
            setOauth2faToken(null);
            setMobileApproval(null);
            setLoginToken(res.loginToken);
            setEmailCode('');
            setStep('emailCode');
            setError(null);
            setNotice(null);
            return;
          }
        } else if (res.status === 'denied') {
          setMobileApproval((prev) => (prev ? { ...prev, status: 'denied' } : null));
          setError('Sign-in request was denied on your mobile device.');
        } else if (res.status === 'expired') {
          setMobileApproval((prev) => (prev ? { ...prev, status: 'expired' } : null));
          setError('Approval request expired. Send a new request.');
        }
      } catch (err) {
        if (!cancelled && err instanceof ApiError && err.status === 410) {
          setMobileApproval((prev) => (prev ? { ...prev, status: 'expired' } : null));
          setError('Approval request expired. Send a new request.');
        }
      } finally {
        inFlight = false;
      }
    };
    const timer = window.setInterval(() => void poll(), 2000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [from, mobileApproval, navigate, step, twoFaMethod]);

  const sendMobileApproval = async () => {
    if (mobileRequesting) return;
    const payload = oauth2faToken
      ? { oauth2fa: oauth2faToken }
      : credentials
        ? { identifier: credentials.email, password: credentials.password }
        : null;
    if (!payload) return;
    setMobileRequesting(true);
    setError(null);
    setNotice(null);
    try {
      const res = await requestTwoFactorApproval(payload);
      setMobileApproval({
        approvalId: res.approvalId,
        pollToken: res.pollToken,
        code: res.code,
        status: 'pending',
      });
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Could not send mobile approval request.');
    } finally {
      setMobileRequesting(false);
    }
  };

  const loginMutation = useMutation({
    mutationFn: login,
    onSuccess: (result, input) => {
      setUnverifiedEmail(null);
      if (result.passkeyRequired && result.challenge && result.ceremonyToken) {
        const { totpCode: _dropTotp, ...baseCreds } = input;
        setCredentials(baseCreds);
        passkeyCeremonySpent.current = false;
        setPasskeyPrompt({ challenge: result.challenge, ceremonyToken: result.ceremonyToken });
        setStep('passkey');
        setError(null);
        setNotice(null);
        void answerPasskey(result);
        return;
      }
      if (result.user && result.tokens) {
        applySession(result.user, result.tokens);
        navigate(from, { replace: true });
        return;
      }
      if (!result.loginToken) {
        setError('Could not start the sign-in. Try again.');
        return;
      }
      const { totpCode: _dropTotp, ...baseCreds } = input;
      setCredentials(baseCreds);
      setLoginToken(result.loginToken);
      setStep('emailCode');
      setEmailCode('');
      setError(null);
      setNotice(null);
    },
    onError: (err, input) => {
      setNotice(null);
      if (err instanceof ApiError && err.code === '2fa_required') {
        const { totpCode: _dropTotp, ...baseCreds } = input;
        setCredentials(baseCreds);
        setStep('totp');
        if (!input.totpCode) {
          setTwoFaMethod('authenticator');
          setMobileApproval(null);
        }
        setError(input.totpCode ? err.message : null);
        setTotpCode('');
        setBackupCode('');
        return;
      }
      if (err instanceof ApiError && /verify your email/i.test(err.message)) {
        const candidate = input.email.trim();
        setUnverifiedEmail(emailCheck.safeParse(candidate).success ? candidate : null);
      } else {
        setUnverifiedEmail(null);
      }
      setError(err.message);
    },
  });

  const resendVerificationMutation = useMutation({
    mutationFn: resendVerification,
    onSuccess: () => {
      setError(null);
      setNotice('We sent a new verification link. Check your email.');
    },
    onError: (err) => {
      setError(err.message);
    },
  });

  const loginBusy = loginMutation.isPending || recaptchaBusy;

  const submitLogin = async (
    values: LoginInput & { skipPasskey?: boolean; lostAuthenticator?: boolean },
  ) => {
    if (loginMutation.isPending || loginSubmitBusy.current) return;
    loginSubmitBusy.current = true;
    setRecaptchaBusy(true);
    try {
      const recaptchaToken = (await recaptcha.current?.execute()) ?? '';
      await loginMutation.mutateAsync({ ...values, recaptchaToken }).catch(() => {
      });
    } catch {
      setError("The reCAPTCHA challenge wasn't completed. Please try again.");
    } finally {
      setRecaptchaBusy(false);
      loginSubmitBusy.current = false;
    }
  };

  const verifyMutation = useMutation({
    mutationFn: ({ token, code }: { token: string; code: string }) => verifyEmailCode(token, code),
    onSuccess: (result) => {
      applySession(result.user, result.tokens);
      navigate(from, { replace: true });
    },
    onError: (err) => {
      setNotice(null);
      setError(err.message);
    },
  });

  const oauthTotpMutation = useMutation({
    mutationFn: ({
      token,
      code,
      lostAuthenticator,
    }: {
      token: string;
      code: string;
      lostAuthenticator?: boolean;
    }) => verifyOAuthTotp(token, code, { lostAuthenticator }),
    onSuccess: (result) => {
      if (result.user && result.tokens) {
        applySession(result.user, result.tokens);
        navigate(from, { replace: true });
        return;
      }
      if (result.email2faRequired && result.loginToken) {
        setOauth2faToken(null);
        setLoginToken(result.loginToken);
        setEmailCode('');
        setStep('emailCode');
        setError(null);
        setNotice(null);
      }
    },
    onError: (err) => {
      setNotice(null);
      setError(err.message);
    },
  });

  const resendMutation = useMutation({
    mutationFn: resendEmailCode,
    onSuccess: () => {
      setEmailCode('');
      setError(null);
      setNotice('We sent a new code. Check your email.');
    },
    onError: (err) => {
      setNotice(null);
      setError(err.message);
    },
  });

  const alert = error && (
    <p role="alert" className="rounded-lg bg-primary-soft px-3 py-2 text-sm text-danger">
      {error}
    </p>
  );

  const body = () => {
    if (mode === 'qr') return <QrLogin onBack={() => setMode('password')} />;

    if (step === 'emailCode' && loginToken) {
      return (
        <form
          noValidate
          onSubmit={(event) => {
            event.preventDefault();
            const trimmed = emailCode.trim();
            if (!trimmed || verifyMutation.isPending) return;
            verifyMutation.mutate({ token: loginToken, code: trimmed });
          }}
          className="space-y-4"
        >
          <p className="text-sm text-ink-secondary">
            {t("loginPage.weEmailedYouASignIn")}
          </p>
          <TextField
            label={t("loginPage.emailCode")}
            inputMode="numeric"
            autoComplete="one-time-code"
            autoFocus
            placeholder="123456"
            value={emailCode}
            onChange={(event) => setEmailCode(event.target.value.slice(0, 12))}
          />
          {notice && <p className="text-sm text-ink-secondary">{notice}</p>}
          {alert}
          <Button
            type="submit"
            loading={verifyMutation.isPending}
            disabled={!emailCode.trim() || verifyMutation.isPending}
            className="w-full"
          >
            {t("loginPage.signIn")}
          </Button>
          <Button
            type="button"
            variant="ghost"
            loading={resendMutation.isPending}
            onClick={() => resendMutation.mutate(loginToken)}
            className="w-full"
          >
            {t("loginPage.sendANewCode")}
          </Button>
          <Button type="button" variant="ghost" onClick={restart} className="w-full">
            {t("common.back")}
          </Button>
        </form>
      );
    }

    if (step === 'passkey' && passkeyPrompt) {
      return (
        <div className="space-y-4">
          <p className="text-sm text-ink-secondary">
            {t("loginPage.confirmWithYourPasskeyToFinish")}
          </p>
          {alert}
          <Button
            type="button"
            loading={passkeyBusy}
            onClick={() => void answerPasskey(passkeyPrompt)}
            className="w-full"
          >
            {t("loginPage.usePasskey")}
          </Button>
          <Button
            type="button"
            variant="ghost"
            loading={loginBusy}
            disabled={loginBusy}
            onClick={() => credentials && void submitLogin({ ...credentials, skipPasskey: true })}
            className="w-full"
          >
            {t("loginPage.useDifferentMethods")}
          </Button>
          <Button type="button" variant="ghost" onClick={restart} className="w-full">
            {t("common.back")}
          </Button>
        </div>
      );
    }

    if (step === 'totp' && (credentials || oauth2faToken)) {
      const totpBusy = oauth2faToken ? oauthTotpMutation.isPending : loginBusy;
      const submitCode = (rawCode: string) => {
        const trimmed = rawCode.trim();
        if (!trimmed || totpBusy) return;
        if (oauth2faToken) {
          oauthTotpMutation.mutate({ token: oauth2faToken, code: trimmed });
        } else if (credentials) {
          void submitLogin({ ...credentials, totpCode: trimmed });
        }
      };

      const switchMethod = (next: TwoFaMethod) => {
        setTwoFaMethod(next);
        setError(null);
        setNotice(null);
        if (next !== 'mobile') setMobileApproval(null);
      };

      const tabs: { id: TwoFaMethod; label: string; Icon: typeof ShieldCheck }[] = [
        { id: 'authenticator', label: 'Authenticator', Icon: ShieldCheck },
        { id: 'backup', label: 'Backup Code', Icon: KeyRound },
        { id: 'mobile', label: 'Mobile', Icon: Smartphone },
      ];

      return (
        <div className="space-y-4">
          <div
            role="tablist"
            aria-label="Two-factor authentication methods"
            className="grid grid-cols-3 border border-[rgba(245,245,245,0.14)] bg-[#050505]"
          >
            {tabs.map(({ id, label, Icon }) => {
              const active = twoFaMethod === id;
              return (
                <button
                  key={id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => switchMethod(id)}
                  className={
                    active
                      ? 'flex items-center justify-center gap-1.5 bg-[#f5f5f5] px-2 py-2 text-xs font-semibold text-[#0a0a0a]'
                      : 'flex items-center justify-center gap-1.5 px-2 py-2 text-xs font-medium text-[rgba(245,245,245,0.6)] transition-colors hover:bg-[rgba(245,245,245,0.06)] hover:text-[#f5f5f5]'
                  }
                >
                  <Icon aria-hidden className="size-3.5 shrink-0" />
                  <span className="truncate">{label}</span>
                </button>
              );
            })}
          </div>

          {twoFaMethod === 'authenticator' && (
            <form
              noValidate
              onSubmit={(event) => {
                event.preventDefault();
                submitCode(totpCode);
              }}
              className="space-y-4"
            >
              <TextField
                label="Google Authenticator, Ente Auth, or compatible TOTP app"
                inputMode="numeric"
                autoComplete="one-time-code"
                autoFocus
                placeholder="123456"
                hint="Enter the 6-digit code from your authenticator app."
                value={totpCode}
                onChange={(event) => setTotpCode(event.target.value.replace(/\s+/g, '').slice(0, 6))}
              />
              {alert}
              <Button
                type="submit"
                loading={totpBusy}
                disabled={!totpCode.trim() || totpBusy}
                className="w-full hover:!border-[#e5e5e5] hover:!bg-[#e5e5e5]"
              >
                {t("loginPage.verify")}
              </Button>
            </form>
          )}

          {twoFaMethod === 'backup' && (
            <form
              noValidate
              onSubmit={(event) => {
                event.preventDefault();
                submitCode(backupCode);
              }}
              className="space-y-4"
            >
              <TextField
                label="Single-use backup recovery code"
                autoComplete="off"
                autoFocus
                placeholder="XXXX-XXXX"
                hint="Enter one of the XXXX-XXXX recovery codes you saved during setup."
                value={backupCode}
                onChange={(event) => setBackupCode(event.target.value.toUpperCase().slice(0, 32))}
              />
              {alert}
              <Button
                type="submit"
                loading={totpBusy}
                disabled={!backupCode.trim() || totpBusy}
                className="w-full hover:!border-[#e5e5e5] hover:!bg-[#e5e5e5]"
              >
                {t("loginPage.verify")}
              </Button>
            </form>
          )}

          {twoFaMethod === 'mobile' && (
            <div className="space-y-4">
              {mobileApproval?.status === 'pending' ? (
                <div className="space-y-3 border border-[rgba(245,245,245,0.16)] bg-[#050505] p-4 text-center">
                  <p className="font-mono text-[11px] uppercase tracking-[0.08em] text-[rgba(245,245,245,0.5)]">
                    Verification code
                  </p>
                  <p className="font-mono text-4xl font-semibold tracking-[0.28em] text-[#f5f5f5]">
                    {mobileApproval.code}
                  </p>
                  <p className="text-xs leading-relaxed text-[rgba(245,245,245,0.75)]">
                    Open OrangChat on your phone and tap Yes, it&apos;s me
                  </p>
                  <p className="flex items-center justify-center gap-1.5 text-[11px] text-[rgba(245,245,245,0.5)]">
                    <Loader2 aria-hidden className="size-3.5 animate-spin" />
                    Waiting for approval...
                  </p>
                </div>
              ) : (
                <p className="text-xs leading-relaxed text-[rgba(245,245,245,0.65)]">
                  Approve this sign-in from an Android phone already signed into OrangChat.
                </p>
              )}
              {alert}
              <button
                type="button"
                disabled={mobileRequesting}
                onClick={() => void sendMobileApproval()}
                className="inline-flex h-10 w-full items-center justify-center gap-2 border border-[#f5f5f5] bg-[#f5f5f5] px-4 text-sm font-semibold text-[#0a0a0a] transition-colors hover:bg-[#e5e5e5] disabled:opacity-60"
              >
                {mobileRequesting ? (
                  <Loader2 aria-hidden className="size-4 animate-spin" />
                ) : (
                  <Smartphone aria-hidden className="size-4" />
                )}
                {mobileApproval?.status === 'pending'
                  ? 'Resend Approval to Mobile'
                  : 'Send Approval to Mobile'}
              </button>
            </div>
          )}

          <div className="space-y-2 pt-1">
            <Button
              type="button"
              variant="ghost"
              loading={totpBusy}
              disabled={totpBusy}
              onClick={() => {
                if (oauth2faToken) {
                  oauthTotpMutation.mutate({
                    token: oauth2faToken,
                    code: '',
                    lostAuthenticator: true,
                  });
                } else if (credentials) {
                  void submitLogin({ ...credentials, lostAuthenticator: true });
                }
              }}
              className="w-full"
            >
              {t("loginPage.lostYourAuthenticator")}
            </Button>
            <Button type="button" variant="ghost" onClick={restart} className="w-full">
              {t("common.back")}
            </Button>
          </div>
        </div>
      );
    }

    return (
      <>
        <OAuthButtons />
        <OAuthDivider />
        <form noValidate onSubmit={handleSubmit(submitLogin)} className="space-y-4">
          <TextField
            label="Email or username"
            type="text"
            autoComplete="username webauthn"
            placeholder="you@example.com or username"
            error={errors.email?.message}
            {...register('email')}
          />
          <PasswordField
            label={t("loginPage.password")}
            autoComplete="current-password"
            error={errors.password?.message}
            {...register('password')}
          />
          {notice && (
            <p role="status" className="rounded-lg bg-primary-soft px-3 py-2 text-sm text-ink">
              {notice}
            </p>
          )}
          {alert}
          {(unverifiedEmail || (error && /verification link/i.test(error))) && (
            <Button
              type="button"
              variant="ghost"
              loading={resendVerificationMutation.isPending}
              disabled={resendVerificationMutation.isPending}
              onClick={() => {
                const target = unverifiedEmail ?? getValues('email').trim();
                if (!emailCheck.safeParse(target).success) {
                  setError('Enter your email address above to resend the verification link.');
                  return;
                }
                resendVerificationMutation.mutate(target);
              }}
              className="w-full"
            >
              Resend verification email
            </Button>
          )}
          <Button
            type="submit"
            loading={loginBusy}
            disabled={!recaptchaReady || loginBusy}
            className="w-full"
          >
            {t("loginPage.logIn")}
          </Button>
        </form>
        {passkeysSupported() && (
          <button
            type="button"
            disabled={passkeyBusy}
            onClick={() => void signInWithPasskey()}
            className="mt-4 flex w-full items-center justify-center gap-2 text-sm text-ink-secondary hover:underline disabled:opacity-60"
          >
            <KeyRound aria-hidden className="size-4" />
            {t("loginPage.signInWithAPasskey")}
          </button>
        )}
        <button
          type="button"
          onClick={() => setMode('qr')}
          className="mt-4 flex w-full items-center justify-center gap-2 text-sm text-ink-secondary hover:underline"
        >
          <QrCode aria-hidden className="size-4" />
          {t("loginPage.signInWithYourPhone")}
        </button>
      </>
    );
  };

  return (
    <AuthLayout
      title={t("loginPage.welcomeBack")}
      subtitle={t("loginPage.logInToKeepTheConversation")}
      footer={
        <>
          {t("loginPage.newToOrangchat")}{" "}
          <Link to="/signup" className="font-medium text-primary hover:underline">
            {t("loginPage.createAnAccount")}
          </Link>
        </>
      }
    >
      {body()}
      <Recaptcha ref={recaptcha} onRequired={onCaptchaRequired} />
    </AuthLayout>
  );
}