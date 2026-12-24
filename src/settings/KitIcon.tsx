import about from "../../design/kitset/svg/kitset-info-line-16.svg";
import back from "../../design/kitset/svg/kitset-chevron-left-line-16.svg";
import bulb from "../../design/kitset/svg/kitset-bulb-line-16.svg";
import cart from "../../design/kitset/svg/kitset-cart-line-16.svg";
import drop from "../../design/kitset/svg/kitset-drop-line-16.svg";
import images from "../../design/kitset/svg/kitset-images-line-16.svg";
import key from "../../design/kitset/svg/kitset-key-line-16.svg";
import keyboard from "../../design/kitset/svg/kitset-keyboard-line-16.svg";
import minus from "../../design/kitset/svg/kitset-minus-line-16.svg";
import monitor from "../../design/kitset/svg/kitset-monitor-line-16.svg";
import palette from "../../design/kitset/svg/kitset-palette-line-16.svg";
import search from "../../design/kitset/svg/kitset-search-line-16.svg";
import sliders from "../../design/kitset/svg/kitset-sliders-line-16.svg";
import sparkle from "../../design/kitset/svg/kitset-sparkle-line-16.svg";
import widgets from "../../design/kitset/svg/kitset-apps-line-16.svg";

const FILES = {
  about,
  back,
  bulb,
  cart,
  drop,
  images,
  key,
  keyboard,
  minus,
  monitor,
  palette,
  search,
  sliders,
  sparkle,
  widgets,
} as const;

export type KitIconName = keyof typeof FILES;

/**
 * A 16 px Kitset icon the Settings and library windows use, straight from
 * the Design chat's files and drawn as a mask in `currentColor`. They stay
 * out of src/design/icons.ts because every page loads that one, the dock
 * included, and only these two windows draw them.
 */
export function KitIcon({ name }: { name: KitIconName }) {
  return (
    <span
      className="kd-set-icon"
      data-icon={name}
      aria-hidden="true"
      style={{ maskImage: `url("${FILES[name]}")` }}
    />
  );
}
