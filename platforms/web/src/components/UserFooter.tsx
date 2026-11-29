import { useState } from 'react';
import { Settings } from 'lucide-react';
import { useAuthStore } from '../stores/auth';
import { usePresenceStore } from '../stores/presence';
import { UserSettingsDialog } from '../features/settings/UserSettingsDialog';
import { Avatar } from './Avatar';
import { CommunityTagBadge, getCommunityTag } from './CommunityTagBadge';
import { DeviceIndicators } from './DeviceIndicators';
import { ActivityStatus } from './ActivityStatus';
import { SelfProfilePopover } from './SelfProfilePopover';
import { clientDevice } from '../features/auth/session';
import { t } from '../lib/i18n';
import { UserName } from './UserName';

const returningFromLink = () => new URLSearchParams(window.location.search).has('connection');
const returningFromKeyErasure = () => new URLSearchParams(window.location.search).has('keyErasure');

type InitialSettingsSection = 'profile' | 'encryption' | 'connections' | undefined;

export function UserFooter() {
  const user = useAuthStore((s) => s.user);
  const livePresence = usePresenceStore((s) => (user ? s[user.id] : undefined));
  const [settingsOpen, setSettingsOpen] = useState(
    () => returningFromLink() || returningFromKeyErasure(),
  );
  const [settingsSection, setSettingsSection] = useState<InitialSettingsSection>(() =>
    returningFromKeyErasure() ? 'encryption' : returningFromLink() ? 'connections' : undefined,
  );
  const [settingsKey, setSettingsKey] = useState(0);

  if (!user) return null;

  const liveStatus = livePresence?.status ?? user.status;
  const liveActivities = livePresence?.activities ?? user.activities;

  const openSettingsOn = (section?: InitialSettingsSection) => {
    setSettingsSection(section);
    setSettingsKey((k) => k + 1);
    setSettingsOpen(true);
  };

  return (
    <div className="flex items-center gap-1.5 border-t border-border bg-surface-0/40 p-2">
      <SelfProfilePopover
        user={user}
        onEditProfile={() => openSettingsOn('profile')}
      >
        <button
          type="button"
          aria-label={`${user.displayName} (@${user.username})`}
          className="flex min-w-0 flex-1 items-center gap-2 rounded-lg p-1 text-left transition-colors hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
        >
          <span className="relative shrink-0">
            <Avatar user={user} status={liveStatus} className="size-8" />
          </span>
          <div className="min-w-0 flex-1 leading-tight">
            <div className="flex min-w-0 items-center gap-1.5">
              <p className="min-w-0 truncate text-sm font-semibold">
                <UserName user={user} />
              </p>
              <CommunityTagBadge tag={getCommunityTag(user)} size="sm" />
            </div>
            {liveActivities?.length ? (
              <ActivityStatus activities={liveActivities} linked={false} />
            ) : (
              <div className="flex items-center gap-1.5 text-xs text-ink-muted">
                <p className="truncate">@{user.username}</p>
                <DeviceIndicators status={liveStatus} devices={[clientDevice]} />
              </div>
            )}
          </div>
        </button>
      </SelfProfilePopover>

      <button
        type="button"
        onClick={() => openSettingsOn(undefined)}
        aria-label={t('userFooter.userSettings')}
        title={t('userFooter.userSettings')}
        className="shrink-0 rounded-lg p-2 text-ink-muted transition-colors hover:bg-surface-2 hover:text-ink"
      >
        <Settings aria-hidden className="size-4" />
      </button>

      <UserSettingsDialog
        key={settingsKey}
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
        initialSection={settingsSection}
      />
    </div>
  );
}