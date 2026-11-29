import type { CSSProperties, ElementType, HTMLAttributes } from "react";
import { useNameStyle, type NameStyleSource } from "../features/profile/nameFonts";

interface UserNameProps extends HTMLAttributes<HTMLElement> {
  user: (NameStyleSource & { displayName?: string }) | null | undefined;
  name?: string | null;
  as?: ElementType;
  style?: CSSProperties;
}

export function UserName({ user, name, as: Tag = "span", style, ...rest }: UserNameProps) {
  const styleFor = useNameStyle();
  let own = styleFor(user);
  if (own && style?.color) {
    const { backgroundImage: _bg, WebkitBackgroundClip: _wc, backgroundClip: _bc, color: _c,
      WebkitTextFillColor: _tf, width: _w, maxWidth: _mw, ...rest2 } = own;
    own = rest2;
  }
  return (
    <Tag {...rest} style={{ ...own, ...style }}>
      {name ?? user?.displayName ?? ""}
    </Tag>
  );
}