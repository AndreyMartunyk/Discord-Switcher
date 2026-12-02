// Minimal in-place DOM patcher. Re-rendering with `innerHTML = ...` throws every element away, and with it the
// keyboard focus, an open <select> popup, an open colour picker, half-typed text in a field and the scroll
// positions inside the page. This patches the existing tree to match the new markup instead, so an element
// that did not change stays the very same node. Children are matched by position (the markup has no keys),
// which is exactly right for this UI: lists are short and every row is rebuilt from state anyway.

/** Parses markup into a detached, inert tree (nothing loads, no scripts run). */
export function parseHtml(html: string): DocumentFragment {
  const tpl = document.createElement('template');
  tpl.innerHTML = html;
  return tpl.content;
}

/**
 * Makes the children of `target` equal to the children of `source`.
 * `keep` is an element whose subtree must not be touched while it still matches its replacement
 * (used for a <select> that is open right now: changing its options closes the native popup).
 */
export function patchChildren(target: Node, source: Node, keep: Element | null = null): void {
  const have = Array.from(target.childNodes);
  const want = Array.from(source.childNodes);
  const common = Math.min(have.length, want.length);
  for (let i = 0; i < common; i++) patchNode(have[i], want[i], keep);
  for (let i = common; i < want.length; i++) target.appendChild(want[i]);
  for (let i = common; i < have.length; i++) target.removeChild(have[i]);
}

function patchNode(cur: Node, next: Node, keep: Element | null): void {
  if (cur.nodeType !== next.nodeType) {
    cur.parentNode?.replaceChild(next, cur);
    return;
  }
  if (cur.nodeType !== Node.ELEMENT_NODE) {
    if (cur.nodeValue !== next.nodeValue) cur.nodeValue = next.nodeValue;
    return;
  }
  const a = cur as Element;
  const b = next as Element;
  if (a.tagName !== b.tagName) {
    a.parentNode?.replaceChild(b, a);
    return;
  }
  if (a === keep && sameControl(a, b)) return;
  // Read the wanted state first: patching the children moves nodes out of `b`.
  const state = wantedState(b);
  patchAttributes(a, b);
  patchChildren(a, b, keep);
  applyState(a, state);
}

/** Same control, as far as the markup can tell: same tag, id and `data-*` identity attributes. */
function sameControl(a: Element, b: Element): boolean {
  return ['id', 'data-change', 'data-i', 'data-id'].every((n) => a.getAttribute(n) === b.getAttribute(n));
}

function patchAttributes(a: Element, b: Element): void {
  for (const attr of Array.from(a.attributes)) if (!b.hasAttribute(attr.name)) a.removeAttribute(attr.name);
  for (const attr of Array.from(b.attributes)) if (a.getAttribute(attr.name) !== attr.value) a.setAttribute(attr.name, attr.value);
}

interface ControlState {
  checked: boolean;
  value: string;
  selectedIndex: number;
}

function wantedState(b: Element): ControlState | null {
  if (b instanceof HTMLInputElement) return { checked: b.checked, value: b.value, selectedIndex: -1 };
  if (b instanceof HTMLSelectElement) return { checked: false, value: '', selectedIndex: b.selectedIndex };
  return null;
}

/**
 * Attributes only describe the *initial* state of a form control; once the user has touched it, the live
 * property is what shows. So after patching, copy the wanted state over, except for a field that is being
 * typed into right now (its text is the user's, not ours).
 */
function applyState(a: Element, want: ControlState | null): void {
  if (!want) return;
  if (a instanceof HTMLInputElement) {
    if (a.checked !== want.checked) a.checked = want.checked;
    if (a !== document.activeElement && a.value !== want.value) a.value = want.value;
  } else if (a instanceof HTMLSelectElement) {
    if (a.selectedIndex !== want.selectedIndex) a.selectedIndex = want.selectedIndex;
  }
}
