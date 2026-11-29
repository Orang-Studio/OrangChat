import { useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import {
  Accessibility,
  Check,
  Code2,
  Download,
  Gamepad2,
  ImagePlus,
  Info,
  Link2,
  Lock,
  LogOut,
  Monitor,
  Paintbrush,
  Palette,
  Puzzle,
  ShieldCheck,
  ScanLine,
  Sliders,
  Trash2,
  Upload,
  User as UserIcon,
  Video,
  X,
} from "lucide-react";
import { type ProfileWidget } from "@orangchat/shared";
import { Button } from "../../components/ui/Button";
import { ImageField } from "../../components/ImageField";
import { Dialog, DialogClose, DialogFullScreenContent } from "../../components/ui/Dialog";
import { TextField } from "../../components/ui/TextField";
import { cn } from "../../lib/cn";
import { errorMessage } from "../../lib/errors";
import { LANGUAGES, endonymOf, setLanguage, t, useLanguage } from "../../lib/i18n";
import {
  BUILTIN_THEMES,
  getPresetById,
  useThemePreset,
  type ThemePresetId,
} from "../../lib/theme";
import {
  APP_BG_OPACITY_MAX,
  APP_BG_OPACITY_MIN,
  setPref,
  usePrefs,
} from "../../lib/prefs";
import { useAppBackground } from "../../lib/appBackground";
import { useInstalledTheme } from "../plugins/themes";
import defaultCss from "../../styles/index.css?raw";
import { toast } from "../../stores/toasts";
import { uploadImage, type UploadKind } from "../uploads/api";
import { getMyConnections } from "../connections/api";
import { getCommunityTag } from "../../components/CommunityTagBadge";
import { CommunityTagPickerSection } from "../profile/CommunityTagPickerSection";
import { NameStyleSection } from "../profile/NameStyleSection";
import { ProfileCard } from "../profile/ProfileCard";
import { ProfileEffectPicker } from "../profile/ProfileEffectPicker";
import { extractProfileEffect, setProfileEffectInCss } from "../profile/profileEffects";
import { FieldTokensSection } from "../profile/FieldTokensSection";
import { WidgetEditor } from "../profile/WidgetEditor";
import { useWidgetCatalogMap } from "../profile/widgetCatalog";
import { resolveLayout } from "../profile/widgets";
import { useAuthStore, authStoreActions } from "../../stores/auth";
import { updateProfile } from "../auth/api";
import { logout } from "../auth/session";
import { DevelopersContent } from "../developers/DevelopersPage";
import { SectionTitle, Toggle } from "./controls";
import { ActivityTab } from "./ActivityTab";
import { ConnectionsTab } from "./ConnectionsTab";
import { PrivacyTab } from "./PrivacyTab";
import { SharingTab } from "./SharingTab";
import { SecurityTab } from "./SecurityTab";
import { AccessibilityTab } from "./AccessibilityTab";
import { SystemTab } from "./SystemTab";
import { DownloadTab } from "./DownloadTab";
import { AboutTab } from "./AboutTab";
import { DevicesTab } from "./DevicesTab";
import { EncryptionTab } from "./EncryptionTab";
import { PluginsTab } from "./PluginsTab";
import { MarketplaceThemes } from "./MarketplaceThemes";
import { ProfileThemesTab } from "./ProfileThemesTab";
import { QrSignInTab } from "./QrSignInTab";

interface UserSettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  initialSection?: SettingsSection;
}

const intToHex = (n: number | null) =>
  n != null ? `#${n.toString(16).padStart(6, "0")}` : "#ff6a1a";
const hexToInt = (hex: string) => parseInt(hex.replace("#", ""), 16);

const PROFILE_CSS_TEMPLATE = `/* OrangChat profile theme - this CSS is sandboxed:
 * it only styles YOUR profile card, can't load external URLs,
 * and can't escape the card box. Every element of the card has a
 * hook class, so anything you can see, you can restyle.
 *
 * LAYOUT
 *   .oc-profile-card        the whole card
 *   .oc-pf-banner           the top banner strip
 *   .oc-pf-banner-img       your banner image (only when you have one)
 *   .oc-pf-inner            padding wrapper below the banner
 *   .oc-pf-avatar           the avatar slot
 *   .oc-pf-avatar-frame     the padded square behind the avatar
 *   .oc-pf-avatar-img       your avatar image
 *   .oc-pf-avatar-fallback  the initial shown when you have no avatar
 *   .oc-pf-body             the info panel
 *   .oc-pf-widgets          the widget stack
 *   .oc-pf-widget           one widget ([data-widget="bio"|"links"|…])
 *   .oc-pf-heading          the small uppercase heading inside a widget
 *
 * IDENTITY
 *   .oc-pf-head             the name + pronouns row
 *   .oc-pf-name             display name
 *   .oc-pf-pronouns         pronouns
 *   .oc-pf-identity         the @username + device row
 *   .oc-pf-username         @username
 *   .oc-pf-devices          the device-icon group
 *   .oc-pf-device           one device icon ([data-device="mobile|browser|desktop"])
 *
 * ACTIVITY (what you are listening to / playing)
 *   .oc-pf-activity         the whole line ([data-kind="listening"|"music"|"game"])
 *   .oc-pf-activity-artwork its artwork (or icon container when none is set)
 *   .oc-pf-activity-icon    its icon
 *   .oc-pf-activity-text    "Listening to <name> - <details>"
 *   .oc-pf-activity-meta    the rich profile-card text column
 *   .oc-pf-activity-name    just the track / game name
 *   .oc-pf-activity-details the optional detail line
 *   .oc-pf-activity-elapsed the live "for 12:34" clock
 *
 * BADGES
 *   .oc-pf-badges           the badge row
 *   .oc-pf-badge            one badge image ([data-badge="early_member"] …)
 *   .oc-pf-badge-<slug>     one specific badge, e.g. .oc-pf-badge-bonfire
 *
 * BIO + MEMBER SINCE
 *   .oc-pf-bio              the About-me block
 *   .oc-pf-bio-text         its text
 *   .oc-pf-member           the Member-since block
 *   .oc-pf-member-text      the date
 *
 * FREE TEXT, LISTS, LINKS, IMAGES
 *   .oc-pf-text             a free-text widget's body
 *   .oc-pf-rows             a details widget's grid
 *   .oc-pf-row-label        one row's label
 *   .oc-pf-row-value        one row's value
 *   .oc-pf-links            a links widget's list
 *   .oc-pf-link             one link
 *   .oc-pf-image            an image widget
 *   .oc-pf-spacer           a space widget
 *   .oc-pf-divider          a divider widget
 *
 * CONNECTIONS
 *   .oc-pf-connections      the whole block
 *   .oc-pf-connections-grid the two-column grid
 *   .oc-pf-connection       one card ([data-provider="steam"|"github"|…])
 *   .oc-pf-connection-<provider>  one provider, e.g. .oc-pf-connection-steam
 *   .oc-pf-connection-icon  its provider glyph
 *   .oc-pf-connection-name  the account name
 *   .oc-pf-connection-verified  the verified check
 *   .oc-pf-connection-sub   the subtitle line
 *
 * STATE HOOKS on .oc-profile-card
 *   [data-status="online"|"idle"|"dnd"|"offline"]
 *   [data-has-banner="true"|"false"], [data-has-avatar="true"|"false"]
 *   --oc-pf-accent          your accent colour, usable anywhere in here
 *
 * ALLOWED: any selector combination (:hover, :nth-child, ::before, …),
 * transitions, transforms, filters, gradients, data: URL images,
 * @media, @supports, @container, @starting-style, @layer, @keyframes.
 * NOT ALLOWED (silently stripped): external url(), @import, @font-face,
 * position: fixed/sticky, and anything outside the card. Write flat
 * selectors - nested rules (&) are not parsed.
 */

.oc-pf-body {
  background: #1a1030;
  color: #e9d5ff;
}
.oc-pf-name {
  color: #c084fc;
  letter-spacing: 0.02em;
}
.oc-pf-banner {
  background: repeating-linear-gradient(45deg, #7c3aed, #7c3aed 10px, #5b21b6 10px, #5b21b6 20px);
}
.oc-pf-avatar-frame {
  background: #1a1030;
  box-shadow: 0 0 0 2px var(--oc-pf-accent);
}
.oc-pf-heading {
  color: #a78bfa;
}
.oc-pf-badge {
  transition: transform 120ms ease;
}
.oc-pf-badge:hover {
  transform: translateY(-2px) scale(1.1);
}
.oc-profile-card[data-status="dnd"] .oc-pf-username {
  color: #fca5a5;
}
`;

function downloadText(filename: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/css" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

const ACCENT_PRESETS = [
  0xff6a1a, 0xf43f5e, 0xec4899, 0xa855f7, 0x6366f1, 0x3b82f6, 0x06b6d4, 0x10b981, 0x84cc16,
  0xeab308, 0xf97316, 0x64748b,
];

type ProfilePane = "identity" | "widgets" | "theme";

function useImagePicker(kind: UploadKind, onPicked: (url: string, preview: string) => void) {
  const ref = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);

  const element = (
    <input
      ref={ref}
      type="file"
      accept="image/png,image/jpeg,image/gif,image/webp"
      className="hidden"
      onChange={(e) => {
        const file = e.target.files?.[0];
        e.target.value = "";
        if (!file) return;
        setBusy(true);
        void uploadImage(file, kind)
          .then((url) => onPicked(url, URL.createObjectURL(file)))
          .catch((error: unknown) => toast.error(errorMessage(error, t("common.error"))))
          .finally(() => setBusy(false));
      }}
    />
  );

  return { element, busy, open: () => ref.current?.click() };
}

function PaneTabs({ value, onChange }: { value: ProfilePane; onChange: (next: ProfilePane) => void }) {
  const panes: { id: ProfilePane; label: string }[] = [
    { id: "identity", label: t("userSettingsDialog.identity") },
    { id: "widgets", label: t("userSettingsDialog.widgets") },
    { id: "theme", label: t("userSettingsDialog.theme") },
  ];
  return (
    <div className="flex gap-1 rounded-xl border border-border bg-surface-2 p-1">
      {panes.map((pane) => (
        <button
          key={pane.id}
          type="button"
          aria-pressed={value === pane.id}
          onClick={() => onChange(pane.id)}
          className={cn(
            "flex-1 rounded-lg px-3 py-1.5 text-sm font-medium transition-colors",
            value === pane.id
              ? "bg-surface-4 text-ink shadow-sm"
              : "text-ink-secondary hover:text-ink",
          )}
        >
          {pane.label}
        </button>
      ))}
    </div>
  );
}

function ProfileTab() {
  const user = useAuthStore((s) => s.user);
  const [pane, setPane] = useState<ProfilePane>("identity");
  const [displayName, setDisplayName] = useState(user?.displayName ?? "");
  const [username, setUsername] = useState(user?.username ?? "");
  const [avatarUrl, setAvatarUrl] = useState(user?.avatarUrl ?? "");
  const [avatarPreview, setAvatarPreview] = useState("");
  const [bannerPreview, setBannerPreview] = useState("");
  const [pronouns, setPronouns] = useState(user?.pronouns ?? "");
  const [bio, setBio] = useState(user?.bio ?? "");
  const [bannerUrl, setBannerUrl] = useState(user?.bannerUrl ?? "");
  const [accentColor, setAccentColor] = useState<number | null>(user?.accentColor ?? null);
  const [nameColor, setNameColor] = useState<number | null>(user?.nameColor ?? null);
  const [nameColorEnd, setNameColorEnd] = useState<number | null>(user?.nameColorEnd ?? null);
  const [nameFont, setNameFont] = useState<string | null>(user?.nameFont ?? null);
  const [profileCss, setProfileCss] = useState(user?.profileCss ?? "");
  const [widgets, setWidgets] = useState<ProfileWidget[]>(() =>
    resolveLayout(user?.profileWidgets),
  );
  const [saved, setSaved] = useState(false);

  const { data: connections } = useQuery({
    queryKey: ["connections", "mine"],
    queryFn: getMyConnections,
  });
  const visibleConnections = useMemo(
    () => connections?.filter((c) => c.visible) ?? [],
    [connections],
  );
  const widgetCatalog = useWidgetCatalogMap();

  const avatarPicker = useImagePicker("avatar", (url, preview) => {
    setAvatarUrl(url);
    setAvatarPreview(preview);
  });
  const bannerPicker = useImagePicker("banner", (url, preview) => {
    setBannerUrl(url);
    setBannerPreview(preview);
  });

  const ifEdited = (next: string, current: string | null) =>
    (next.trim() || null) === current ? undefined : next.trim() || null;

  const mutation = useMutation({
    mutationFn: () =>
      updateProfile({
        displayName: displayName.trim() || undefined,
        username: username.trim() || undefined,
        avatarUrl: ifEdited(avatarUrl, user?.avatarUrl ?? null),
        pronouns: pronouns.trim() ? pronouns.trim() : null,
        bio: bio.trim() ? bio.trim() : null,
        bannerUrl: ifEdited(bannerUrl, user?.bannerUrl ?? null),
        accentColor,
        nameColor,
        nameColorEnd,
        nameFont,
        profileCss: profileCss.length ? profileCss : null,
        profileWidgets: widgets,
      }),
    onSuccess: (updated) => {
      authStoreActions.setUser(updated);
      setAvatarPreview("");
      setBannerPreview("");
      setWidgets(resolveLayout(updated.profileWidgets));
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    },
  });

  const revert = () => {
    if (!user) return;
    setDisplayName(user.displayName);
    setUsername(user.username);
    setAvatarUrl(user.avatarUrl ?? "");
    setBannerUrl(user.bannerUrl ?? "");
    setAvatarPreview("");
    setBannerPreview("");
    setPronouns(user.pronouns ?? "");
    setBio(user.bio ?? "");
    setAccentColor(user.accentColor);
    setNameColor(user.nameColor);
    setNameColorEnd(user.nameColorEnd);
    setNameFont(user.nameFont);
    setProfileCss(user.profileCss ?? "");
    setWidgets(resolveLayout(user.profileWidgets));
  };

  if (!user) return null;

  const draft = {
    displayName: displayName.trim(),
    username: username.trim(),
    avatarUrl: avatarUrl.trim() || null,
    bannerUrl: bannerUrl.trim() || null,
    pronouns: pronouns.trim() || null,
    bio: bio.trim() || null,
    accentColor,
    nameColor,
    nameColorEnd,
    nameFont,
    profileCss: profileCss.length ? profileCss : null,
    widgets,
  };
  const baseline = {
    displayName: user.displayName,
    username: user.username,
    avatarUrl: user.avatarUrl,
    bannerUrl: user.bannerUrl,
    pronouns: user.pronouns,
    bio: user.bio,
    accentColor: user.accentColor,
    nameColor: user.nameColor,
    nameColorEnd: user.nameColorEnd,
    nameFont: user.nameFont,
    profileCss: user.profileCss,
    widgets: resolveLayout(user.profileWidgets),
  };
  const dirty = JSON.stringify(draft) !== JSON.stringify(baseline);

  const fieldClass =
    "w-full rounded-lg border border-border bg-surface-1 px-3 py-2 text-sm placeholder:text-ink-muted hover:border-border-strong";

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        if (dirty) mutation.mutate();
      }}
      className="space-y-4"
    >
      {avatarPicker.element}
      {bannerPicker.element}

      <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_20rem] lg:items-start">
        <div className="order-2 space-y-4 lg:order-1">
          <PaneTabs value={pane} onChange={setPane} />

          {pane === "identity" && (
            <div className="space-y-4">
              <TextField
                label={t("userSettingsDialog.displayName")}
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                maxLength={64}
              />
              <TextField
                label={t("userSettingsDialog.username")}
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                maxLength={32}
                hint={t("userSettingsDialog.lowercaseLettersNumbersUnderscoresAndDots")}
              />
              <TextField
                label={t("userSettingsDialog.pronouns")}
                value={pronouns}
                onChange={(e) => setPronouns(e.target.value)}
                maxLength={40}
                placeholder={t("userSettingsDialog.theyThem")}
              />
              <div className="space-y-1.5">
                <div className="flex items-baseline justify-between">
                  <label
                    htmlFor="oc-bio"
                    className="block text-sm font-medium text-ink-secondary"
                  >
                    {t("userSettingsDialog.aboutMe")}
                  </label>
                  <span className="text-xs tabular-nums text-ink-muted">{bio.length}/4000</span>
                </div>
                <textarea
                  id="oc-bio"
                  value={bio}
                  onChange={(e) => setBio(e.target.value)}
                  maxLength={4000}
                  rows={5}
                  placeholder={t("userSettingsDialog.tellPeopleAboutYourself")}
                  className={cn(fieldClass, "resize-y")}
                />
                <p className="text-xs text-ink-muted">
                  {t("userSettingsDialog.markdownAndLinksWork")}
                </p>
              </div>

              <div className="space-y-2">
                <label className="block text-sm font-medium text-ink-secondary">
                  {t("userSettingsDialog.accentColor")}
                </label>
                <div className="flex flex-wrap items-center gap-1.5">
                  {ACCENT_PRESETS.map((preset) => (
                    <button
                      key={preset}
                      type="button"
                      onClick={() => setAccentColor(preset)}
                      aria-label={intToHex(preset)}
                      aria-pressed={accentColor === preset}
                      style={{ background: intToHex(preset) }}
                      className={cn(
                        "size-7 rounded-full border-2 transition-transform hover:scale-110",
                        accentColor === preset ? "border-ink" : "border-transparent",
                      )}
                    />
                  ))}
                  <label
                    className="relative size-7 cursor-pointer overflow-hidden rounded-full border border-dashed border-border-strong"
                    title={t("userSettingsDialog.customColor")}
                  >
                    <input
                      type="color"
                      aria-label={t("userSettingsDialog.customColor")}
                      value={intToHex(accentColor)}
                      onChange={(e) => setAccentColor(hexToInt(e.target.value))}
                      className="absolute -inset-2 cursor-pointer opacity-0"
                    />
                    <Palette
                      aria-hidden
                      className="pointer-events-none absolute inset-0 m-auto size-3.5 text-ink-muted"
                    />
                  </label>
                  {accentColor != null && (
                    <button
                      type="button"
                      onClick={() => setAccentColor(null)}
                      className="text-sm text-ink-muted transition-colors hover:text-ink"
                    >
                      {t("userSettingsDialog.clear")}
                    </button>
                  )}
                </div>
              </div>

              <div className="border-t border-border pt-4">
                <NameStyleSection
                  name={displayName || user.displayName}
                  color={nameColor}
                  colorEnd={nameColorEnd}
                  onColorEnd={setNameColorEnd}
                  onColor={setNameColor}
                  font={nameFont}
                  onFont={setNameFont}
                />
              </div>

              <div className="border-t border-border pt-4">
                <CommunityTagPickerSection />
              </div>

              <div className="border-t border-border pt-4">
                <ProfileEffectPicker
                  value={extractProfileEffect(profileCss)}
                  onChange={(effectId) =>
                    setProfileEffectInCss(profileCss, effectId) !== profileCss &&
                    setProfileCss(setProfileEffectInCss(profileCss, effectId))
                  }
                />
              </div>
            </div>
          )}

          {pane === "widgets" && (
            <div className="space-y-5">
              <div className="space-y-2">
                <p className="text-xs text-ink-muted">{t("userSettingsDialog.widgetsIntro")}</p>
                <WidgetEditor value={widgets} onChange={setWidgets} />
              </div>
              <div className="space-y-2 border-t border-border pt-4">
                <SectionTitle>{t("userSettingsDialog.pushedFields")}</SectionTitle>
                <FieldTokensSection fields={user.profileFields} />
              </div>
            </div>
          )}

          {pane === "theme" && (
            <div className="space-y-2">
              <p className="text-xs text-ink-muted">
                {t("userSettingsDialog.styleYourProfileCardHoweverYou")}
              </p>
              <textarea
                value={profileCss}
                onChange={(e) => setProfileCss(e.target.value)}
                maxLength={100_000}
                rows={14}
                spellCheck={false}
                placeholder={t("userSettingsDialog.ocPfBodyBackground1a1030")}
                className={cn(fieldClass, "resize-y font-mono text-xs")}
              />
              <div className="flex flex-wrap gap-2">
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  onClick={() => setProfileCss(PROFILE_CSS_TEMPLATE)}
                >
                  {t("userSettingsDialog.loadStarter")}
                </Button>
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  onClick={() =>
                    downloadText("orangchat-profile-template.css", PROFILE_CSS_TEMPLATE)
                  }
                >
                  <Download aria-hidden className="size-4" />
                  {t("userSettingsDialog.downloadTemplate")}
                </Button>
                {profileCss.length > 0 && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="text-danger hover:text-danger"
                    onClick={() => setProfileCss("")}
                  >
                    {t("userSettingsDialog.clear")}
                  </Button>
                )}
              </div>
            </div>
          )}
        </div>

        <div className="order-1 space-y-3 lg:sticky lg:top-0 lg:order-2">
          <ProfileCard
            data={{
              displayName: displayName || user.displayName,
              username,
              avatarUrl: avatarPreview || avatarUrl.trim() || null,
              bannerUrl: bannerPreview || bannerUrl.trim() || null,
              accentColor,
              nameColor,
              nameColorEnd,
              nameFont,
              pronouns: pronouns.trim() || null,
              bio: bio.trim() || null,
              status: user.status,
              createdAt: user.createdAt,
              badges: user.badges,
              communityTag: getCommunityTag(user),
              profileCss: profileCss.length ? profileCss : null,
              profileWidgets: widgets,
              profileFields: user.profileFields,
              widgetCatalog,
              connections: visibleConnections,
            }}
            edit={{
              onPickAvatar: avatarPicker.open,
              onPickBanner: bannerPicker.open,
              busy: avatarPicker.busy ? "avatar" : bannerPicker.busy ? "banner" : null,
            }}
          />

          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ink-muted">
            <span className="flex items-center gap-1">
              <Upload aria-hidden className="size-3.5" />
              {t("userSettingsDialog.clickThePictureToChangeIt")}
            </span>
            {(avatarPreview || avatarUrl) && (
              <button
                type="button"
                onClick={() => {
                  setAvatarUrl("");
                  setAvatarPreview("");
                }}
                className="transition-colors hover:text-danger"
              >
                {t("userSettingsDialog.removeAvatar")}
              </button>
            )}
            {(bannerPreview || bannerUrl) && (
              <button
                type="button"
                onClick={() => {
                  setBannerUrl("");
                  setBannerPreview("");
                }}
                className="transition-colors hover:text-danger"
              >
                {t("userSettingsDialog.removeBanner")}
              </button>
            )}
          </div>

          <p className="text-xs text-ink-muted">
            {t("userSettingsDialog.signedInAs")}{" "}
            <span className="text-ink-secondary">{user.email}</span>
          </p>
        </div>
      </div>

      {mutation.isError && (
        <p role="alert" className="rounded-lg bg-primary-soft px-3 py-2 text-sm text-danger">
          {mutation.error.message}
        </p>
      )}

      <div
        className={cn(
          dirty && "sticky bottom-0",
          "-mx-1 flex items-center gap-2 border-t border-border bg-surface-2/95 px-1 py-2.5 backdrop-blur",
        )}
      >
        <span className="min-w-0 flex-1 truncate text-xs text-ink-muted">
          {dirty ? t("userSettingsDialog.unsavedChanges") : saved ? t("userSettingsDialog.savedExclamation") : ""}
        </span>
        {dirty && (
          <Button type="button" variant="ghost" size="sm" onClick={revert}>
            {t("common.reset")}
          </Button>
        )}
        <Button type="submit" loading={mutation.isPending} disabled={!dirty} size="sm">
          {t("userSettingsDialog.saveProfile")}
        </Button>
      </div>
    </form>
  );
}

const CUSTOM_CSS_EXAMPLE = `/* Overrides the app's design tokens. Unlayered rules like these
 * outrank the built-in theme, so a plain :root block is enough. */
:root {
  --oc-primary: #22c55e;
  --oc-primary-hover: #4ade80;
  --oc-primary-soft: rgba(34, 197, 94, 0.16);
  --oc-surface-1: #0d1512;
  --oc-surface-2: #101a16;
}
`;

function CustomCssSection() {
  const user = useAuthStore((s) => s.user);
  const fileRef = useRef<HTMLInputElement>(null);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState(user?.customCss ?? "");

  const mutation = useMutation({
    mutationFn: (css: string | null) => updateProfile({ customCss: css }),
    onSuccess: (updated) => {
      authStoreActions.setUser(updated);
      setDraft(updated.customCss ?? "");
    },
  });

  const onFile = async (file: File | undefined) => {
    setError(null);
    if (!file) return;
    if (file.size > 100_000) {
      setError(t("userSettingsDialog.cssFileIsTooLarge"));
      return;
    }
    const text = await file.text();
    setDraft(text);
    mutation.mutate(text);
  };

  const hasCss = Boolean(user?.customCss);
  const dirty = draft !== (user?.customCss ?? "");

  return (
    <div className="space-y-3">
      <SectionTitle>{t("userSettingsDialog.customCssTheme")}</SectionTitle>
      <p className="text-xs text-ink-muted">
        {t("userSettingsDialog.restyleTheAppForYourselfPaste")}
      </p>
      <textarea
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        maxLength={100_000}
        rows={6}
        spellCheck={false}
        aria-label={t("userSettingsDialog.customCss")}
        placeholder={t("userSettingsDialog.rootOcPrimary22c55e")}
        className="w-full resize-y rounded-lg border border-border bg-surface-1 px-3 py-2 font-mono text-xs"
      />
      <input
        ref={fileRef}
        type="file"
        accept=".css,text/css"
        className="hidden"
        onChange={(e) => void onFile(e.target.files?.[0] ?? undefined)}
      />
      <div className="flex flex-wrap gap-2">
        <Button
          size="sm"
          disabled={!dirty}
          loading={mutation.isPending}
          onClick={() => mutation.mutate(draft.trim() ? draft : null)}
        >
          {dirty ? t("userSettingsDialog.applyCss") : t("userSettingsDialog.applied")}
        </Button>
        <Button variant="secondary" size="sm" onClick={() => fileRef.current?.click()}>
          <Upload aria-hidden className="size-4" />
          {t("userSettingsDialog.uploadCss")}
        </Button>
        <Button variant="secondary" size="sm" onClick={() => setDraft(CUSTOM_CSS_EXAMPLE)}>
          {t("userSettingsDialog.loadExample")}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          onClick={() => downloadText("orangchat-default.css", defaultCss)}
        >
          <Download aria-hidden className="size-4" />
          {t("userSettingsDialog.downloadDefault")}
        </Button>
        {hasCss && (
          <Button
            variant="ghost"
            size="sm"
            className="text-danger hover:text-danger"
            loading={mutation.isPending}
            onClick={() => mutation.mutate(null)}
          >
            {t("common.remove")}
          </Button>
        )}
      </div>
      {hasCss && !dirty && <p className="text-xs text-success">{t("userSettingsDialog.customCssIsActive")}</p>}
      {error && <p className="text-xs text-danger">{error}</p>}
      {mutation.isError && <p className="text-xs text-danger">{mutation.error.message}</p>}
    </div>
  );
}

function AppBackgroundSection() {
  const bgUrl = useAppBackground((s) => s.url);
  const bgSource = useAppBackground((s) => s.source);
  const opacity = useAppBackground((s) => s.opacity);
  const setUploadedBackground = useAppBackground((s) => s.setUploadedBackground);
  const setUrlBackground = useAppBackground((s) => s.setUrlBackground);
  const clearBackground = useAppBackground((s) => s.clearBackground);
  const setOpacity = useAppBackground((s) => s.setOpacity);

  const fileInputRef = useRef<HTMLInputElement>(null);
  const [urlInput, setUrlInput] = useState(bgSource === "url" && bgUrl ? bgUrl : "");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const onFilePick = async (file: File | undefined) => {
    if (!file) return;
    setError(null);
    setBusy(true);
    try {
      await setUploadedBackground(file);
      setUrlInput("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not save background image.");
    } finally {
      setBusy(false);
      if (fileInputRef.current) fileInputRef.current.value = "";
    }
  };

  const onApplyUrl = async () => {
    setError(null);
    setBusy(true);
    try {
      await setUrlBackground(urlInput);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not apply background URL.");
    } finally {
      setBusy(false);
    }
  };

  const pct = Math.round(opacity * 100);

  return (
    <div className="space-y-3.5">
      <div className="flex items-center justify-between gap-2">
        <SectionTitle>App &amp; Chat Background</SectionTitle>
        <span className="font-mono text-[11px] tabular-nums text-ink-muted">
          OPACITY {pct}%
        </span>
      </div>
      <p className="text-xs text-ink-muted">
        Set a subtle wallpaper behind all channels and DMs. Per-DM backgrounds override this image
        and share the opacity control below. Messages stay transparent with no opaque blocks.
      </p>

      <input
        ref={fileInputRef}
        type="file"
        accept="image/png,image/jpeg,image/gif,image/webp"
        className="hidden"
        onChange={(e) => void onFilePick(e.target.files?.[0])}
      />

      <div className="flex flex-wrap items-center gap-2">
        <Button
          type="button"
          variant="secondary"
          size="sm"
          loading={busy}
          onClick={() => fileInputRef.current?.click()}
        >
          <ImagePlus aria-hidden className="size-4" />
          Upload Background
        </Button>
        {bgUrl && (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="text-danger hover:text-danger"
            disabled={busy}
            onClick={() => {
              setUrlInput("");
              void clearBackground();
            }}
          >
            <Trash2 aria-hidden className="size-4" />
            Remove Background
          </Button>
        )}
      </div>

      <div className="flex gap-2">
        <input
          type="url"
          value={urlInput}
          onChange={(e) => setUrlInput(e.target.value)}
          placeholder="Or paste an image URL (https://...)"
          aria-label="Background image URL"
          className="h-9 min-w-0 flex-1 border border-border bg-surface-1 px-3 text-sm text-ink placeholder:text-ink-muted focus:border-primary focus:outline-none"
        />
        <Button
          type="button"
          variant="secondary"
          size="sm"
          disabled={busy || !urlInput.trim()}
          onClick={() => void onApplyUrl()}
        >
          Apply URL
        </Button>
      </div>

      <div className="space-y-1.5 border border-border bg-surface-2 p-3">
        <div className="flex items-center justify-between text-xs">
          <label htmlFor="oc-bg-opacity" className="font-medium text-ink-secondary">
            Background opacity
          </label>
          <span className="font-mono text-[11px] tabular-nums text-ink-muted">
            {pct}% (default 18%)
          </span>
        </div>
        <input
          id="oc-bg-opacity"
          type="range"
          min={APP_BG_OPACITY_MIN}
          max={APP_BG_OPACITY_MAX}
          step={0.01}
          value={opacity}
          onChange={(e) => setOpacity(Number(e.target.value))}
          className="w-full accent-[var(--oc-primary)]"
        />
        <div className="flex justify-between font-mono text-[10px] uppercase tracking-wider text-ink-muted">
          <span>5% Subtle</span>
          <span>18% Balanced</span>
          <span>45% Vivid</span>
        </div>
      </div>

      {bgUrl && (
        <div className="relative overflow-hidden border border-border bg-surface-0 p-3">
          <img
            src={bgUrl}
            alt="Chat background preview"
            className="pointer-events-none absolute inset-0 h-full w-full object-cover"
            style={{ opacity }}
          />
          <div
            aria-hidden
            className="pointer-events-none absolute inset-0"
            style={{
              background:
                "linear-gradient(180deg, rgba(0,0,0,0.42) 0%, rgba(0,0,0,0.22) 50%, rgba(0,0,0,0.5) 100%)",
            }}
          />
          <div className="relative z-10 space-y-2">
            <div className="px-2 py-1 transition-colors hover:bg-white/[0.04]">
              <p className="text-xs font-semibold text-ink">
                Rasa <span className="ml-1 font-normal text-ink-muted">Today at 14:20</span>
              </p>
              <p className="text-xs text-ink-secondary">
                Messages float transparently over your wallpaper with crisp readability.
              </p>
            </div>
            <div className="border border-white/10 bg-black/45 px-2.5 py-1.5 text-xs text-ink-muted backdrop-blur-md">
              Message #general
            </div>
          </div>
        </div>
      )}

      {error && <p className="text-xs text-danger">{error}</p>}
    </div>
  );
}

function AppearanceTab({ onNavigate }: { onNavigate: (to: SettingsSection) => void }) {
  const presetId = useThemePreset((s) => s.presetId);
  const setPreset = useThemePreset((s) => s.setPreset);
  const activeMarketplaceTheme = useInstalledTheme((s) => s.installed);
  const installedLibrary = useInstalledTheme((s) => s.library);
  const activateTheme = useInstalledTheme((s) => s.activate);
  const deactivateTheme = useInstalledTheme((s) => s.deactivate);
  const removeTheme = useInstalledTheme((s) => s.remove);
  const developerMode = usePrefs((s) => s.developerMode);
  const customCssActive = useAuthStore((s) => Boolean(s.user?.customCss));

  const currentPreset = getPresetById(presetId);

  const selectBuiltIn = (id: ThemePresetId) => {
    if (activeMarketplaceTheme) deactivateTheme();
    setPreset(id);
  };

  return (
    <div className="space-y-6">
      <div className="space-y-3">
        <div className="flex items-center justify-between gap-2">
          <SectionTitle>Installed &amp; Active Themes</SectionTitle>
          <span className="font-mono text-[11px] uppercase tracking-wider text-ink-muted">
            {activeMarketplaceTheme ? "MARKETPLACE OVERRIDE" : `PRESET // ${currentPreset.id}`}
          </span>
        </div>

        <div className="space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-3 border border-border bg-surface-2 p-3">
            <div className="flex min-w-0 items-center gap-3">
              <div className="flex shrink-0 gap-0.5">
                {currentPreset.swatches.map((hex, i) => (
                  <span
                    key={`${currentPreset.id}-${i}`}
                    className="h-6 w-2.5 border border-white/10"
                    style={{ background: hex }}
                  />
                ))}
              </div>
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <p className="truncate text-sm font-medium text-ink">{currentPreset.name}</p>
                  {!activeMarketplaceTheme && (
                    <span className="border border-primary/50 bg-primary-soft px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-wider text-primary">
                      Active
                    </span>
                  )}
                </div>
                <p className="truncate text-xs text-ink-muted">{currentPreset.description}</p>
              </div>
            </div>
            {presetId !== "default-dark" && (
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() => selectBuiltIn("default-dark")}
              >
                Reset to Default
              </Button>
            )}
          </div>

          {/* installed marketplace themes */}
          {installedLibrary.map((theme) => {
            const isActive = activeMarketplaceTheme?.id === theme.id;
            return (
              <div
                key={theme.id}
                className={cn(
                  "flex flex-wrap items-center justify-between gap-3 border bg-surface-2 p-3",
                  isActive ? "border-primary" : "border-border",
                )}
              >
                <div className="flex min-w-0 items-center gap-3">
                  <div className="flex shrink-0 gap-0.5">
                    {Object.values(theme.vars)
                      .slice(0, 4)
                      .map((color, idx) => (
                        <span
                          key={`${theme.id}-${idx}`}
                          className="h-6 w-2.5 border border-white/10"
                          style={{ background: color }}
                        />
                      ))}
                  </div>
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <p className="truncate text-sm font-medium text-ink">{theme.name}</p>
                      <span className="border border-border-strong bg-surface-3 px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-wider text-ink-secondary">
                        Marketplace
                      </span>
                      {isActive && (
                        <span className="border border-primary/50 bg-primary-soft px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-wider text-primary">
                          Active
                        </span>
                      )}
                    </div>
                    {theme.authors && theme.authors.length > 0 && (
                      <p className="truncate text-xs text-ink-muted">
                        by {theme.authors.join(", ")}
                      </p>
                    )}
                  </div>
                </div>
                <div className="flex items-center gap-1.5">
                  <Button
                    type="button"
                    size="sm"
                    variant={isActive ? "secondary" : "primary"}
                    onClick={() => (isActive ? deactivateTheme() : activateTheme(theme.id))}
                  >
                    {isActive ? "Deactivate" : "Activate"}
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    className="text-danger hover:text-danger"
                    aria-label={`Remove ${theme.name}`}
                    onClick={() => removeTheme(theme.id)}
                  >
                    <Trash2 aria-hidden className="size-4" />
                  </Button>
                </div>
              </div>
            );
          })}

          {customCssActive && (
            <div className="flex items-center justify-between border border-border bg-surface-2 px-3 py-2 text-xs">
              <span className="text-ink-secondary">
                Custom CSS theme override is currently active.
              </span>
              <span className="font-mono text-[10px] uppercase tracking-wider text-success">
                CUSTOM CSS
              </span>
            </div>
          )}
        </div>

        <div className="flex flex-wrap gap-2 pt-1">
          <Button variant="secondary" size="sm" onClick={() => onNavigate("themes")}>
            <Palette aria-hidden className="size-4" />
            {t("userSettingsDialog.browseAppThemes")}
          </Button>
          <Button variant="secondary" size="sm" onClick={() => onNavigate("profile_themes")}>
            <Paintbrush aria-hidden className="size-4" />
            {t("userSettingsDialog.browseProfileThemes")}
          </Button>
        </div>
      </div>

      <div className="space-y-3 border-t border-border pt-5">
        <div className="flex items-center justify-between gap-2">
          <SectionTitle>Built-in Themes</SectionTitle>
          <span className="font-mono text-[11px] uppercase tracking-wider text-ink-muted">
            {BUILTIN_THEMES.length} PRESETS
          </span>
        </div>
        <p className="text-xs text-ink-muted">
          Click any theme to apply it immediately across the entire app.
        </p>

        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
          {BUILTIN_THEMES.map((preset) => {
            const selected = !activeMarketplaceTheme && presetId === preset.id;
            return (
              <button
                key={preset.id}
                type="button"
                aria-pressed={selected}
                onClick={() => selectBuiltIn(preset.id)}
                className={cn(
                  "group flex items-start justify-between gap-3 border p-3 text-left transition-colors",
                  selected
                    ? "border-primary bg-surface-3"
                    : "border-border bg-surface-2 hover:border-border-strong hover:bg-surface-3/60",
                )}
              >
                <div className="min-w-0 flex-1 space-y-2">
                  <div className="flex items-center gap-2">
                    <span className="truncate text-sm font-medium text-ink">{preset.name}</span>
                    {selected && (
                      <Check aria-hidden className="size-3.5 shrink-0 text-primary" />
                    )}
                  </div>
                  <p className="line-clamp-1 text-xs text-ink-muted">{preset.description}</p>
                  <div className="flex items-center gap-1 pt-0.5">
                    {preset.swatches.map((swatch, idx) => (
                      <span
                        key={`${preset.id}-sw-${idx}`}
                        className="h-3.5 flex-1 border border-white/10"
                        style={{ backgroundColor: swatch }}
                      />
                    ))}
                  </div>
                </div>
              </button>
            );
          })}
        </div>
      </div>

      <div className="border-t border-border pt-5">
        <AppBackgroundSection />
      </div>

      {/* developer mode */}
      <div className="space-y-3 border-t border-border pt-5">
        <SectionTitle>Developer Mode</SectionTitle>
        <Toggle
          checked={developerMode}
          onChange={(next) => setPref("developerMode", next)}
          label="Developer Mode"
          hint="Show the Developers tab in Settings to manage bots and API tokens"
        />
      </div>

      <div className="border-t border-border pt-5">
        <LanguageSection />
      </div>

      <div className="border-t border-border pt-5">
        <AppIconSection />
      </div>

      <div className="border-t border-border pt-5">
        <CustomCssSection />
      </div>
    </div>
  );
}

function AppIconSection() {
  const user = useAuthStore((s) => s.user);
  const [preview, setPreview] = useState("");
  const [error, setError] = useState<string | null>(null);

  const save = async (url: string, blob: string) => {
    setError(null);
    setPreview(blob);
    try {
      const updated = await updateProfile({ appIconUrl: url || null });
      authStoreActions.setUser(updated);
      setPreview("");
    } catch (e) {
      setPreview("");
      setError(e instanceof Error ? e.message : t("userSettingsDialog.couldNotSaveTheIcon"));
    }
  };

  return (
    <div className="space-y-3">
      <SectionTitle>{t("userSettingsDialog.appIcon")}</SectionTitle>
      <p className="text-xs text-ink-muted">
        {t("userSettingsDialog.replacesTheOrangchatMarkForYou")}
      </p>
      <ImageField
        label={t("userSettingsDialog.icon")}
        kind="app-icon"
        rounded="md"
        value={user?.appIconUrl ?? ""}
        preview={preview}
        onChange={(url, blob) => void save(url, blob)}
        hint={t("userSettingsDialog.squareImagesWorkBestLeaveEmpty")}
      />
      {error && <p className="text-xs text-danger">{error}</p>}
    </div>
  );
}

function LanguageSection() {
  const pref = useLanguage((s) => s.pref);
  const language = useLanguage((s) => s.language);

  const option = (value: typeof pref, label: string) => (
    <button
      key={value}
      type="button"
      aria-pressed={pref === value}
      onClick={() => setLanguage(value)}
      className={cn(
        "flex items-center gap-2 rounded-lg border px-3 py-2 text-sm transition-colors",
        pref === value ? "border-primary bg-primary-soft" : "border-border hover:border-border-strong",
      )}
    >
      {label}
    </button>
  );

  return (
    <div className="space-y-3">
      <SectionTitle>{t("language.title")}</SectionTitle>
      <p className="text-xs text-ink-muted">{t("language.description")}</p>
      <div className="flex flex-wrap gap-2">
        {option("system", t("language.system"))}
        {LANGUAGES.map(({ code, endonym }) => option(code, endonym))}
      </div>
      {pref === "system" && (
        <p className="text-xs text-ink-muted">
          {t("language.systemHint", { language: endonymOf(language) })}
        </p>
      )}
      {language !== "en" && <p className="text-xs text-warning">{t("language.incomplete")}</p>}
    </div>
  );
}

type SettingsSection =
  | "profile"
  | "connections"
  | "activity"
  | "privacy"
  | "sharing"
  | "security"
  | "qr_sign_in"
  | "devices"
  | "encryption"
  | "plugins"
  | "themes"
  | "profile_themes"
  | "accessibility"
  | "appearance"
  | "system"
  | "developers"
  | "download"
  | "about";

interface SettingsNavItem {
  id: SettingsSection;
  label: string;
  icon: typeof UserIcon;
}

function navGroups(developerMode: boolean): { title: string; items: SettingsNavItem[] }[] {
  return [
    {
      title: t("userSettingsDialog.navGroupAccount"),
      items: [
        { id: "profile", label: t("userSettingsDialog.navProfile"), icon: UserIcon },
        { id: "connections", label: t("userSettingsDialog.navConnections"), icon: Link2 },
        { id: "activity", label: t("userSettingsDialog.navActivity"), icon: Gamepad2 },
      ],
    },
    {
      title: t("userSettingsDialog.navGroupPrivacySecurity"),
      items: [
        { id: "privacy", label: t("userSettingsDialog.navPrivacy"), icon: Sliders },
        { id: "security", label: t("userSettingsDialog.navSecurity"), icon: ShieldCheck },
        { id: "encryption", label: t("userSettingsDialog.navEncryption"), icon: Lock },
        { id: "devices", label: t("userSettingsDialog.navDevices"), icon: Monitor },
        { id: "qr_sign_in", label: t("userSettingsDialog.navScanSignInQr"), icon: ScanLine },
      ],
    },
    {
      title: t("userSettingsDialog.navGroupAppearance"),
      items: [
        { id: "appearance", label: t("userSettingsDialog.navAppearance"), icon: Paintbrush },
        { id: "themes", label: t("userSettingsDialog.navTheme"), icon: Palette },
        { id: "profile_themes", label: t("userSettingsDialog.navProfileTheme"), icon: Paintbrush },
        { id: "accessibility", label: t("userSettingsDialog.navAccessibility"), icon: Accessibility },
        { id: "plugins", label: t("userSettingsDialog.navPlugins"), icon: Puzzle },
      ],
    },
    {
      title: t("userSettingsDialog.navGroupApp"),
      items: [
        { id: "sharing", label: t("userSettingsDialog.navCameraMic"), icon: Video },
        { id: "system", label: t("userSettingsDialog.navSystem"), icon: Monitor },
        ...(developerMode
          ? [{ id: "developers" as const, label: t("developersPage.developers"), icon: Code2 }]
          : []),
        { id: "download", label: t("userSettingsDialog.navDownloadApp"), icon: Download },
        { id: "about", label: t("userSettingsDialog.navAbout"), icon: Info },
      ],
    },
  ];
}

function sectionTitle(section: SettingsSection): string {
  const titles: Record<SettingsSection, string> = {
    profile: t("userSettingsDialog.sectionTitleProfile"),
    connections: t("userSettingsDialog.sectionTitleConnections"),
    activity: t("userSettingsDialog.sectionTitleActivity"),
    privacy: t("userSettingsDialog.sectionTitlePrivacy"),
    sharing: t("userSettingsDialog.sectionTitleCameraMicrophone"),
    security: t("userSettingsDialog.sectionTitleSecurity"),
    qr_sign_in: t("userSettingsDialog.sectionTitleScanSignInQr"),
    devices: t("userSettingsDialog.sectionTitleDevices"),
    encryption: t("userSettingsDialog.sectionTitleEncryption"),
    plugins: t("userSettingsDialog.sectionTitlePlugins"),
    themes: t("userSettingsDialog.sectionTitleTheme"),
    profile_themes: t("userSettingsDialog.sectionTitleProfileTheme"),
    accessibility: t("userSettingsDialog.sectionTitleAccessibility"),
    appearance: t("userSettingsDialog.sectionTitleAppearance"),
    system: t("userSettingsDialog.sectionTitleSystem"),
    developers: t("developersPage.developers"),
    download: t("userSettingsDialog.sectionTitleDownloadApp"),
    about: t("userSettingsDialog.sectionTitleAbout"),
  };
  return titles[section];
}

function SectionBody({
  section,
  onNavigate,
}: {
  section: SettingsSection;
  onNavigate: (to: SettingsSection) => void;
}) {
  switch (section) {
    case "profile":
      return <ProfileTab />;
    case "connections":
      return <ConnectionsTab />;
    case "privacy":
      return <PrivacyTab />;
    case "activity":
      return <ActivityTab />;
    case "sharing":
      return <SharingTab />;
    case "security":
      return <SecurityTab />;
    case "qr_sign_in":
      return <QrSignInTab />;
    case "devices":
      return <DevicesTab />;
    case "encryption":
      return <EncryptionTab />;
    case "plugins":
      return <PluginsTab />;
    case "themes":
      return <MarketplaceThemes />;
    case "profile_themes":
      return <ProfileThemesTab />;
    case "accessibility":
      return <AccessibilityTab />;
    case "appearance":
      return <AppearanceTab onNavigate={onNavigate} />;
    case "system":
      return <SystemTab />;
    case "developers":
      return <DevelopersContent />;
    case "download":
      return <DownloadTab />;
    case "about":
      return <AboutTab />;
  }
}

export function UserSettingsDialog({
  open,
  onOpenChange,
  initialSection,
}: UserSettingsDialogProps) {
  const [section, setSection] = useState<SettingsSection>(initialSection ?? "profile");
  const developerMode = usePrefs((s) => s.developerMode);
  const logoutMutation = useMutation({ mutationFn: logout });

  useEffect(() => {
    if (!developerMode && section === "developers") {
      setSection("appearance");
    }
  }, [developerMode, section]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogFullScreenContent title={sectionTitle(section)} className="oc-settings-oranges">
        <div className="flex min-h-0 flex-1 flex-col bg-surface-0 md:flex-row">
          <nav
            aria-label={t("userSettingsDialog.settingsSections")}
            className="flex shrink-0 gap-1 overflow-x-auto border-b border-border bg-surface-0 p-2 md:w-64 md:flex-col md:overflow-y-auto md:border-b-0 md:border-r md:p-4"
          >
            {navGroups(developerMode).map((group) => (
              <div key={group.title} className="shrink-0 md:shrink md:pb-3">
                <p
                  aria-hidden
                  className="px-3 pb-1.5 pt-2 font-mono text-[11px] font-medium uppercase tracking-[0.14em] text-ink-muted first:pt-0"
                >
                  {group.title}
                </p>
                {group.items.map(({ id, label, icon: Icon }) => (
                  <button
                    key={id}
                    type="button"
                    aria-current={section === id}
                    onClick={() => setSection(id)}
                    className={cn(
                      "flex w-full shrink-0 items-center gap-2.5 border-l-2 px-3 py-2 text-sm font-medium transition-colors",
                      "md:w-full",
                      section === id
                        ? "border-primary bg-surface-3 text-ink"
                        : "border-transparent text-ink-secondary hover:bg-surface-2 hover:text-ink",
                    )}
                  >
                    <Icon
                      aria-hidden
                      className={cn("size-4 shrink-0", section === id ? "text-primary" : "")}
                    />
                    {label}
                  </button>
                ))}
              </div>
            ))}
            <div className="mt-auto hidden border-t border-border pt-2 md:block">
              <button
                type="button"
                onClick={() => logoutMutation.mutate()}
                disabled={logoutMutation.isPending}
                className="flex w-full items-center gap-2.5 border-l-2 border-transparent px-3 py-2 text-sm font-medium text-danger transition-colors hover:bg-danger/10"
              >
                <LogOut aria-hidden className="size-4 shrink-0" />
                {t("userSettingsDialog.signOut")}
              </button>
            </div>
          </nav>

          <div className="flex min-h-0 min-w-0 flex-1 flex-col bg-surface-0">
            <header className="flex shrink-0 items-center justify-between gap-4 border-b border-border bg-surface-2 px-5 py-3.5 md:px-8">
              <div className="min-w-0">
                <p className="font-mono text-[10px] uppercase tracking-[0.16em] text-ink-muted">
                  SETTINGS
                </p>
                <h1 className="truncate text-lg font-semibold tracking-tight text-ink">
                  {sectionTitle(section)}
                </h1>
              </div>
              <DialogClose
                aria-label={t("userSettingsDialog.closeSettings")}
                className="flex shrink-0 items-center gap-2 border border-border px-2.5 py-1.5 text-sm text-ink-muted transition-colors hover:border-border-strong hover:bg-surface-3 hover:text-ink"
              >
                <X aria-hidden className="size-4" />
                <kbd className="hidden font-mono text-[11px] font-medium uppercase md:inline">Esc</kbd>
              </DialogClose>
            </header>

            <div className="min-h-0 flex-1 overflow-y-auto px-5 py-6 md:px-8">
              <div className={cn("mx-auto", section === "profile" ? "max-w-4xl" : "max-w-[720px]")}>
                <SectionBody section={section} onNavigate={setSection} />
                <div className="mt-6 border-t border-border pt-4 md:hidden">
                  <Button
                    variant="ghost"
                    className="w-full justify-start text-danger hover:text-danger"
                    loading={logoutMutation.isPending}
                    onClick={() => logoutMutation.mutate()}
                  >
                    <LogOut aria-hidden className="size-4" />
                    {t("userSettingsDialog.signOut")}
                  </Button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </DialogFullScreenContent>
    </Dialog>
  );
}