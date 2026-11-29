import { z } from 'zod';
export const usernameSchema = z
  .string()
  .min(2, 'Username must be at least 2 characters')
  .max(32, 'Username must be at most 32 characters')
  .regex(/^[a-z0-9_.]+$/, 'Use lowercase letters, numbers, underscores, and dots');
export const passwordSchema = z
  .string()
  .min(8, 'Password must be at least 8 characters')
  .max(200, 'Password is too long');
export const displayNameSchema = z.string().min(1).max(64);
export const presenceStatusSchema = z.enum(['online', 'idle', 'dnd', 'offline']);
export const signupSchema = z.object({
  email: z.string().email(),
  username: usernameSchema,
  displayName: displayNameSchema.optional(),
  password: passwordSchema,
  recaptchaToken: z.string().optional(),
});
export type SignupInput = z.infer<typeof signupSchema>;
export const loginSchema = z.object({
  email: z.string().email(),
  password: z.string().min(1),
  totpCode: z.string().min(1).max(32).optional(),
  recaptchaToken: z.string().optional(),
});
export type LoginInput = z.infer<typeof loginSchema>;
export const dmPrivacySchema = z.enum(['everyone', 'friends', 'none']);
export const friendRequestPrivacySchema = z.enum(['everyone', 'mutual', 'none']);
export const updateProfileSchema = z
  .object({
    username: usernameSchema.optional(),
    displayName: displayNameSchema.optional(),
    avatarUrl: z.string().url().nullable().optional(),
    status: presenceStatusSchema.optional(),
    bio: z.string().max(4000).nullable().optional(),
    bannerUrl: z.string().url().nullable().optional(),
    accentColor: z.number().int().min(0).max(0xffffff).nullable().optional(),
    nameColor: z.number().int().min(0).max(0xffffff).nullable().optional(),
  nameColorEnd: z.number().int().min(0).max(0xffffff).nullable().optional(),
    nameFont: z.string().max(64).nullable().optional(),
    pronouns: z.string().max(40).nullable().optional(),
    customCss: z.string().max(100_000).nullable().optional(),
    appIconUrl: z.string().nullable().optional(),
    profileCss: z.string().max(100_000).nullable().optional(),
    profileWidgets: z
      .array(
        z.object({
          id: z.string().max(64).optional(),
          type: z.string().min(1).max(64),
          hidden: z.boolean().optional(),
          config: z.record(z.string(), z.unknown()).optional(),
        }),
      )
      .max(24)
      .optional(),
    dmPrivacy: dmPrivacySchema.optional(),
    friendRequestPrivacy: friendRequestPrivacySchema.optional(),
    typingIndicators: z.boolean().optional(),
    typingText: z.string().trim().max(20).nullable().optional(),
    notifyFriendRequests: z.boolean().optional(),
    notifyFriendAccepted: z.boolean().optional(),
    notifyFriendOnline: z.boolean().optional(),
    e2eeStrict: z.boolean().optional(),
    gameActivity: z.boolean().optional(),
    communityTagServerId: z.string().nullable().optional(),
  })
  .refine((data) => Object.keys(data).length > 0, { message: 'No fields to update' });
export type UpdateProfileInput = z.infer<typeof updateProfileSchema>;
export const createServerSchema = z.object({
  name: z.string().min(1).max(100),
  iconUrl: z.string().url().optional(),
});
export type CreateServerInput = z.infer<typeof createServerSchema>;

export const updateServerSchema = z
  .object({
    name: z.string().min(1).max(100).optional(),
    iconUrl: z.string().url().nullable().optional(),
    description: z.string().max(1024).nullable().optional(),
    vanityCode: z.string().nullable().optional(),
    communityTag: z.string().max(4).nullable().optional(),
    communityTagIcon: z.string().nullable().optional(),
    communityTagColor: z.number().int().min(0).max(0xffffff).nullable().optional(),
  })
  .refine((data) => Object.keys(data).length > 0, { message: 'No fields to update' });
export type UpdateServerInput = z.infer<typeof updateServerSchema>;
export const channelTypeSchema = z.enum(['text', 'voice', 'category']);
export const createChannelSchema = z.object({
  name: z.string().min(1).max(100),
  type: channelTypeSchema.default('text'),
  topic: z.string().max(1024).optional(),
  parentCategoryId: z.string().optional(),
});
export type CreateChannelInput = z.infer<typeof createChannelSchema>;
export const createRoleSchema = z.object({
  name: z.string().min(1).max(100),
  color: z.number().int().min(0).max(0xffffff).optional(),
  permissions: z.string().regex(/^\d+$/).optional(),
  icon: z.string().nullable().optional(),
});
export type CreateRoleInput = z.infer<typeof createRoleSchema>;

export const updateRoleSchema = z.object({
  name: z.string().min(1).max(100).optional(),
  color: z.number().int().min(0).max(0xffffff).optional(),
  permissions: z.string().regex(/^\d+$/).optional(),
  position: z.number().int().min(1).optional(),
  icon: z.string().nullable().optional(),
});
export type UpdateRoleInput = z.infer<typeof updateRoleSchema>;
export const createInviteSchema = z.object({
  expiresInSeconds: z.number().int().positive().optional(),
  maxUses: z.number().int().positive().optional(),
});
export type CreateInviteInput = z.infer<typeof createInviteSchema>;