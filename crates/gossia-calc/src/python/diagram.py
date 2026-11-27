# gossia.diagram (DESIGN.md, "Diagrams, 0.8.0"): boxes and the lines between
# them, laid out by Gossia, drawn as SVG for a chart function:
#
#     import gossia.diagram as dg
#
#     @chart("Approvals")
#     def approvals(steps, nexts, *, width, height):
#         d = dg.Diagram(direction="right")
#         for step, nxt in zip(steps, nexts):
#             d.node(step, shape="round")
#             if nxt:
#                 d.edge(step, nxt)
#         return d.svg(width, height)
#
# Boxes are placed automatically: in ranks along the edges (layout="layered")
# or as a tree (layout="tree"). Text and lines are drawn in the chart's text
# colour (`currentColor`) and boxes are filled with the surface, so a
# diagram follows the report's colours and the window's light or dark theme.

import math as _math
from _gossia import text_width as _text_em, layered as _layered, tree as _tree

_FONT = 'Inter'
_SURFACE = '#fcfcfb'
_INK = '#0b0b0b'
_SERIES = ['#2a78d6', '#eb6834', '#1baf7a', '#eda100',
           '#e87ba4', '#008300', '#6250d6', '#e34948']
_DIRECTIONS = ('down', 'right', 'up', 'left')
_LAYOUTS = ('layered', 'tree')
_SHAPES = ('box', 'round', 'ellipse', 'circle', 'diamond', 'note', 'stadium')
_ENDS = ('none', 'arrow', 'open', 'triangle', 'diamond', 'hollow_diamond', 'circle')
_PAD_X = 8.0
_PAD_Y = 6.0
_LINE = 1.25
_END_LENGTH = {'none': 0.0, 'arrow': 7.0, 'open': 0.0, 'triangle': 9.0,
               'diamond': 11.0, 'hollow_diamond': 11.0, 'circle': 7.0}
_LOOP = 26.0


def _esc(text):
    return (str(text).replace('&', '&amp;').replace('<', '&lt;')
            .replace('>', '&gt;').replace('"', '&quot;'))


def _f(v):
    text = '%.1f' % v
    return '0' if text == '-0.0' else (text[:-2] if text.endswith('.0') else text)


def _text(value):
    """What a value reads as in a box."""
    value = PLAIN(value)
    if value is None:
        return ''
    if hasattr(value, 'isoformat'):
        return value.isoformat()
    if isinstance(value, float) and value == int(value):
        return str(int(value))
    return str(value)


def _width(text, size, bold=False):
    return _text_em(text) * size * (1.06 if bold else 1.0)


def _wrap(text, size, limit, bold=False):
    """The lines of `text`, broken between words to fit `limit` points; a
    word longer than that keeps its own line."""
    lines = []
    for para in text.split('\n'):
        line = ''
        for word in para.split(' '):
            trial = word if not line else line + ' ' + word
            if line and _width(trial, size, bold) > limit:
                lines.append(line)
                line = word
            else:
                line = trial
        lines.append(line)
    return lines


def _fnv(text):
    h = 0xcbf29ce484222325
    for ch in text:
        h = ((h ^ ord(ch)) * 0x100000001b3) & 0xffffffffffffffff
    return '%010x' % (h >> 24)


class _Node:
    pass


class _Edge:
    pass


class Diagram:
    """Boxes and the lines between them, laid out when drawn by svg()."""

    def __init__(self, direction='down', layout='layered', node_gap=16, rank_gap=40,
                 font_size=10, max_text_width=160, stack_leaves=False):
        if direction not in _DIRECTIONS:
            raise ValueError('the direction is down, right, up or left, not %r' % (direction,))
        if layout not in _LAYOUTS:
            raise ValueError("the layout is 'layered' or 'tree', not %r" % (layout,))
        if stack_leaves and layout != 'tree':
            raise ValueError("stack_leaves goes with layout='tree'")
        self.direction = direction
        self.layout = layout
        self.node_gap = float(node_gap)
        self.rank_gap = float(rank_gap)
        self.font_size = float(font_size)
        self.max_text_width = float(max_text_width)
        self.stack_leaves = bool(stack_leaves)
        self._nodes = []
        self._index = {}
        self._edges = []

    def node(self, key, label=None, *, lines=None, shape='box', colour=None, fill=None,
             image=None, dashed=False, width=None, subtitle=None, badge=None):
        """A box. `label` is its title (the key when not given); `subtitle`
        is a line (or a list of lines) under it, without a rule; `lines` are
        its compartments, each a list of lines of text under a rule. `image`
        is a data: URI drawn in a circle at the left; `badge` is a short text
        (initials) drawn there in a filled circle in place of an image."""
        key = PLAIN(key)
        if key in self._index:
            if getattr(self._nodes[self._index[key]], 'auto', False):
                node = self._nodes[self._index[key]]
            else:
                raise ValueError('the box %s is in the diagram twice' % _text(key))
        else:
            node = _Node()
            self._index[key] = len(self._nodes)
            self._nodes.append(node)
        if shape not in _SHAPES:
            raise ValueError('a shape is one of %s, not %r' % (', '.join(_SHAPES), shape))
        node.auto = False
        node.key = key
        node.label = _text(key) if label is None else _text(label)
        if lines is not None:
            lines = PLAIN(lines)
            if isinstance(lines, (str, bytes, dict)):
                raise TypeError('lines are a list of compartments, each a list of lines')
            node.lines = []
            for part in lines:
                part = PLAIN(part)
                if isinstance(part, str):
                    part = [part]
                node.lines.append([_text(t) for t in part])
            if node.lines and shape not in ('box', 'round'):
                raise ValueError("compartments go in a 'box' or 'round' shape, not %r" % shape)
        else:
            node.lines = []
        node.shape = shape
        node.colour = _colour(colour, 'colour')
        node.fill = _colour(fill, 'fill')
        if image is not None:
            image = _text(image)
            if not image.startswith('data:image/'):
                raise ValueError('an image is a data: URI (data:image/...), not a file or '
                                 'a web address')
        node.image = image
        if subtitle is None:
            node.subtitle = []
        else:
            subtitle = PLAIN(subtitle)
            if isinstance(subtitle, (list, tuple)):
                node.subtitle = [_text(t) for t in subtitle if t is not None]
            else:
                node.subtitle = [_text(subtitle)]
        node.badge = None if badge is None or _text(badge) == '' else _text(badge)
        if node.badge and image:
            raise ValueError('a box has an image or a badge, not both')
        if (node.subtitle or node.badge) and shape not in ('box', 'round'):
            raise ValueError("a subtitle or badge goes in a 'box' or 'round' shape, not %r"
                             % shape)
        node.dashed = bool(dashed)
        node.width = None if width is None else float(width)
        return key

    def _auto(self, key):
        key = PLAIN(key)
        if key not in self._index:
            self.node(key)
            self._nodes[self._index[key]].auto = True
        return self._index[key]

    def edge(self, a, b, *, label=None, head='arrow', tail='none', dashed=False,
             colour=None, width=1.0):
        """A line from box `a` to box `b`; a box is made for a key not seen
        yet."""
        for end, what in ((head, 'head'), (tail, 'tail')):
            if end not in _ENDS:
                raise ValueError('a %s is one of %s, not %r' % (what, ', '.join(_ENDS), end))
        edge = _Edge()
        edge.a = self._auto(a)
        edge.b = self._auto(b)
        edge.label = None if label is None else _text(label)
        edge.head = head
        edge.tail = tail
        edge.dashed = bool(dashed)
        edge.colour = _colour(colour, 'colour')
        edge.width = float(width)
        self._edges.append(edge)

    # ----------------------------------------------------------- measuring

    def _measure(self, node):
        size = self.font_size
        line_h = size * _LINE
        bold = bool(node.lines or node.subtitle)
        limit = node.width - 2 * _PAD_X if node.width else self.max_text_width
        title = _wrap(node.label, size, limit, bold) if node.label else []
        sub = [l for t in node.subtitle for l in _wrap(t, size, limit)]
        parts = [[l for t in part for l in _wrap(t, size, limit)] for part in node.lines]
        widths = [_width(t, size, bold) for t in title] + [_width(t, size) for t in sub]
        for part in parts:
            widths += [_width(t, size) for t in part]
        text_w = max(widths + [0.0])
        title_h = max(len(title) + len(sub), 1) * line_h
        h = title_h + 2 * _PAD_Y
        for part in parts:
            h += max(len(part), 1) * line_h + 2 * _PAD_Y
        image_d = 0.0
        if node.image or node.badge:
            image_d = max(title_h, 24.0)
            text_w += image_d + _PAD_X
            h = max(h, image_d + 2 * _PAD_Y)
        w = node.width if node.width else text_w + 2 * _PAD_X
        w = max(w, 2 * _PAD_X + size)
        if node.shape == 'stadium':
            w += h / 2
        elif node.shape == 'ellipse':
            w, h = w * 1.25, h * 1.35
        elif node.shape == 'circle':
            w = h = max(w, h) * 1.1
        elif node.shape == 'diamond':
            w, h = w * 1.5 + 8, h * 1.6
        elif node.shape == 'note':
            w += 6
        node.title_lines = title
        node.sub_lines = sub
        node.parts = parts
        node.image_d = image_d
        node.size = (w, h)

    # ------------------------------------------------------------- drawing

    def svg(self, width, height, title=None, legend=None):
        """Lays the diagram out and gives its SVG, scaled down to fit
        `width` by `height` points (never up) and centred."""
        width, height = float(width), float(height)
        for node in self._nodes:
            self._measure(node)
        widths = [n.size[0] for n in self._nodes]
        heights = [n.size[1] for n in self._nodes]
        if self.layout == 'tree':
            parents = [-1] * len(self._nodes)
            for e in self._edges:
                if e.a == e.b:
                    raise ValueError('in a tree a box cannot lead to itself (%s)'
                                     % self._nodes[e.a].label)
                if parents[e.b] != -1:
                    raise ValueError('in a tree each box has one edge into it at most, but '
                                     '%s has two' % self._nodes[e.b].label)
                parents[e.b] = e.a
            centres, node_routes, dw, dh = _tree(widths, heights, parents, self.stack_leaves,
                                                 self.direction, self.node_gap, self.rank_gap)
            routes = [node_routes[e.b] for e in self._edges]
        else:
            centres, routes, dw, dh = _layered(widths, heights, [e.a for e in self._edges],
                                               [e.b for e in self._edges], self.direction,
                                               self.node_gap, self.rank_gap)
        loops = any(e.a == e.b for e in self._edges)
        if loops:
            if self.direction in ('down', 'up'):
                dw += _LOOP
            else:
                dh += _LOOP
        uid = 'dg' + _fnv(repr([n.label for n in self._nodes]) + repr(len(self._edges))
                          + repr((width, height)))

        out = []
        top = 8.0
        if title:
            out.append('<text x="8" y="%s" font-size="11" font-weight="600" '
                       'fill="currentColor">%s</text>' % (_f(top + 11), _esc(_text(title))))
            top += 18
        if legend:
            x = 8.0
            for name, colour in legend:
                name = _text(name)
                out.append('<rect x="%s" y="%s" width="8" height="8" rx="2" fill="%s"/>'
                           % (_f(x), _f(top + 2), colour))
                out.append('<text x="%s" y="%s" font-size="9" fill="currentColor">%s</text>'
                           % (_f(x + 11), _f(top + 9), _esc(name)))
                x += 11 + _width(name, 9) + 12
            top += 16
        left, right, bottom = 8.0, width - 8.0, height - 6.0
        avail_w, avail_h = max(right - left, 1.0), max(bottom - top - 4, 1.0)
        scale = 1.0
        if dw > 0 and dh > 0:
            scale = min(1.0, avail_w / dw, avail_h / dh)
        ox = left + (avail_w - dw * scale) / 2
        oy = top + 4 + (avail_h - dh * scale) / 2
        out.append('<g transform="translate(%s %s) scale(%s)">' % (_f(ox), _f(oy),
                                                                  ('%.4f' % scale).rstrip('0').rstrip('.')))
        labels = []
        for k, e in enumerate(self._edges):
            if e.a == e.b:
                self._loop(out, labels, e, centres[e.a])
            else:
                self._edge(out, labels, e, list(routes[k]), centres)
        for i, node in enumerate(self._nodes):
            self._box(out, node, centres[i], '%s-%d' % (uid, i))
        out.extend(labels)
        out.append('</g>')
        return ('<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s" '
                'viewBox="0 0 %s %s" font-family="%s" color="%s">'
                % (_f(width), _f(height), _f(width), _f(height), _FONT, _INK)
                + '<rect width="100%%" height="100%%" fill="%s" class="background"/>' % _SURFACE
                + ''.join(out) + '</svg>')

    def _rank_vector(self):
        return {'down': (0.0, 1.0), 'up': (0.0, -1.0),
                'right': (1.0, 0.0), 'left': (-1.0, 0.0)}[self.direction]

    def _box(self, out, node, centre, uid):
        cx, cy = centre
        w, h = node.size
        x0, y0 = cx - w / 2, cy - h / 2
        stroke = node.colour or 'currentColor'
        attrs = 'stroke="%s" stroke-width="%s"' % (stroke, '1.5' if node.colour else '1')
        if not node.colour:
            attrs += ' stroke-opacity="0.6"'
        if node.dashed:
            attrs += ' stroke-dasharray="4 3"'
        shape = self._outline(node, x0, y0, w, h)
        out.append(shape % ('fill="%s" class="surface"' % _SURFACE))
        if node.fill:
            out.append(shape % ('fill="%s"' % node.fill))
        elif node.colour:
            out.append(shape % ('fill="%s" fill-opacity="0.12"' % node.colour))
        out.append(shape % ('fill="none" ' + attrs))
        if node.shape == 'note':
            out.append('<path d="M%s %s v6 h6" fill="none" %s/>'
                       % (_f(x0 + w - 6), _f(y0), attrs))

        size = self.font_size
        line_h = size * _LINE
        title_h = max(len(node.title_lines) + len(node.sub_lines), 1) * line_h
        bold = bool(node.parts or node.sub_lines)
        y = y0 + _PAD_Y
        if node.shape == 'diamond' or node.shape in ('ellipse', 'circle'):
            y = cy - title_h / 2
        if node.image:
            d = node.image_d
            ix, iy = x0 + _PAD_X, cy - d / 2 if not node.parts else y0 + _PAD_Y
            out.append('<clipPath id="%s"><circle cx="%s" cy="%s" r="%s"/></clipPath>'
                       % (uid, _f(ix + d / 2), _f(iy + d / 2), _f(d / 2)))
            out.append('<image href="%s" x="%s" y="%s" width="%s" height="%s" '
                       'preserveAspectRatio="xMidYMid slice" clip-path="url(#%s)"/>'
                       % (_esc(node.image), _f(ix), _f(iy), _f(d), _f(d), uid))
            tx, anchor = ix + d + _PAD_X, 'start'
            y = (iy + d / 2 - title_h / 2) if not node.parts else y
        elif node.badge:
            d = node.image_d
            ix, iy = x0 + _PAD_X, cy - d / 2 if not node.parts else y0 + _PAD_Y
            out.append('<circle cx="%s" cy="%s" r="%s" fill="%s"/>'
                       % (_f(ix + d / 2), _f(iy + d / 2), _f(d / 2), node.colour or '#8c8c8c'))
            badge_size = min(size, d * 0.42)
            out.append('<text x="%s" y="%s" font-size="%s" text-anchor="middle" '
                       'font-weight="600" fill="#ffffff">%s</text>'
                       % (_f(ix + d / 2), _f(iy + d / 2 + 0.36 * badge_size), _f(badge_size),
                          _esc(node.badge)))
            tx, anchor = ix + d + _PAD_X, 'start'
            y = (iy + d / 2 - title_h / 2) if not node.parts else y
        else:
            tx, anchor = cx, 'middle'
        weight = ' font-weight="600"' if bold else ''
        for i, line in enumerate(node.title_lines):
            out.append('<text x="%s" y="%s" font-size="%s" text-anchor="%s" '
                       'fill="currentColor"%s>%s</text>'
                       % (_f(tx), _f(y + i * line_h + line_h / 2 + 0.36 * size), _f(size),
                          anchor, weight, _esc(line)))
        first = len(node.title_lines)
        for i, line in enumerate(node.sub_lines):
            out.append('<text x="%s" y="%s" font-size="%s" text-anchor="%s" '
                       'fill="currentColor" fill-opacity="0.7">%s</text>'
                       % (_f(tx), _f(y + (first + i) * line_h + line_h / 2 + 0.36 * size),
                          _f(size), anchor, _esc(line)))
        y = y0 + _PAD_Y + title_h + _PAD_Y
        if (node.image or node.badge) and node.parts:
            y = max(y, y0 + node.image_d + 2 * _PAD_Y)
        for part in node.parts:
            out.append('<line x1="%s" y1="%s" x2="%s" y2="%s" %s/>'
                       % (_f(x0), _f(y), _f(x0 + w), _f(y), attrs))
            y += _PAD_Y
            for i, line in enumerate(part):
                out.append('<text x="%s" y="%s" font-size="%s" fill="currentColor">%s</text>'
                           % (_f(x0 + _PAD_X), _f(y + i * line_h + line_h / 2 + 0.36 * size),
                              _f(size), _esc(line)))
            y += max(len(part), 1) * line_h + _PAD_Y

    def _outline(self, node, x, y, w, h):
        """The shape's element, with a %s for its paint."""
        s = node.shape
        if s in ('box', 'note'):
            if s == 'note':
                return ('<path d="M%s %s H%s L%s %s V%s H%s Z" %%s/>'
                        % (_f(x), _f(y), _f(x + w - 6), _f(x + w), _f(y + 6), _f(y + h), _f(x)))
            return ('<rect x="%s" y="%s" width="%s" height="%s" rx="2" %%s/>'
                    % (_f(x), _f(y), _f(w), _f(h)))
        if s in ('round', 'stadium'):
            r = 8.0 if s == 'round' else h / 2
            return ('<rect x="%s" y="%s" width="%s" height="%s" rx="%s" %%s/>'
                    % (_f(x), _f(y), _f(w), _f(h), _f(r)))
        if s in ('ellipse', 'circle'):
            return ('<ellipse cx="%s" cy="%s" rx="%s" ry="%s" %%s/>'
                    % (_f(x + w / 2), _f(y + h / 2), _f(w / 2), _f(h / 2)))
        return ('<path d="M%s %s L%s %s L%s %s L%s %s Z" %%s/>'
                % (_f(x + w / 2), _f(y), _f(x + w), _f(y + h / 2), _f(x + w / 2), _f(y + h),
                   _f(x), _f(y + h / 2)))

    def _inside(self, node, centre, p):
        w, h = node.size
        dx, dy = abs(p[0] - centre[0]) / (w / 2 or 1), abs(p[1] - centre[1]) / (h / 2 or 1)
        if node.shape in ('ellipse', 'circle'):
            return dx * dx + dy * dy <= 1.0
        if node.shape == 'diamond':
            return dx + dy <= 1.0
        return dx <= 1.0 and dy <= 1.0

    def _clip(self, node, centre, outside):
        """Where the line from `outside` to the box's centre meets its
        outline, for the shapes that are not boxes."""
        if node.shape not in ('ellipse', 'circle', 'diamond'):
            return None
        lo, hi = 0.0, 1.0
        for _ in range(24):
            mid = (lo + hi) / 2
            p = (outside[0] + (centre[0] - outside[0]) * mid,
                 outside[1] + (centre[1] - outside[1]) * mid)
            if self._inside(node, centre, p):
                hi = mid
            else:
                lo = mid
        return (outside[0] + (centre[0] - outside[0]) * hi,
                outside[1] + (centre[1] - outside[1]) * hi)

    def _edge(self, out, labels, e, route, centres):
        if len(route) < 2:
            return
        a, b = self._nodes[e.a], self._nodes[e.b]
        curved = self.layout == 'layered'
        if curved:
            v = self._rank_vector()
            sign = 1.0 if ((route[-1][0] - route[0][0]) * v[0]
                           + (route[-1][1] - route[0][1]) * v[1]) >= 0 else -1.0
            t0 = t1 = (v[0] * sign, v[1] * sign)
        else:
            t0 = _unit(route[0], route[1])
            t1 = _unit(route[-2], route[-1])
        clipped = self._clip(a, centres[e.a], route[1])
        if clipped:
            route[0] = clipped
            t0 = _unit(clipped, route[1])
        clipped = self._clip(b, centres[e.b], route[-2])
        if clipped:
            route[-1] = clipped
            t1 = _unit(route[-2], clipped)
        colour = e.colour or 'currentColor'
        tip, tail = route[-1], route[0]
        cut = _END_LENGTH[e.head]
        if cut:
            route[-1] = (tip[0] - t1[0] * cut, tip[1] - t1[1] * cut)
        cut = _END_LENGTH[e.tail]
        if cut:
            route[0] = (tail[0] + t0[0] * cut, tail[1] + t0[1] * cut)
        d = _curve(route, t0, t1) if curved else _rounded(route)
        attrs = 'fill="none" stroke="%s" stroke-width="%s"' % (colour, _f(e.width))
        if not e.colour:
            attrs += ' stroke-opacity="0.7"'
        if e.dashed:
            attrs += ' stroke-dasharray="5 3"'
        out.append('<path d="%s" %s/>' % (d, attrs))
        _end(out, e.head, tip, t1, colour, e.width)
        _end(out, e.tail, tail, (-t0[0], -t0[1]), colour, e.width)
        if e.label:
            mx, my = _middle(route)
            self._edge_label(labels, e.label, mx, my)

    def _loop(self, out, labels, e, centre):
        node = self._nodes[e.a]
        w, h = node.size
        cx, cy = centre
        colour = e.colour or 'currentColor'
        if self.direction in ('down', 'up'):
            x = cx + w / 2
            start, end = (x, cy - 5), (x + 2, cy + 5)
            c1, c2 = (x + _LOOP, cy - 16), (x + _LOOP, cy + 16)
            t1 = _unit(c2, end)
        else:
            y = cy + h / 2
            start, end = (cx - 5, y), (cx + 5, y + 2)
            c1, c2 = (cx - 16, y + _LOOP), (cx + 16, y + _LOOP)
            t1 = _unit(c2, end)
        attrs = 'fill="none" stroke="%s" stroke-width="%s"' % (colour, _f(e.width))
        if not e.colour:
            attrs += ' stroke-opacity="0.7"'
        if e.dashed:
            attrs += ' stroke-dasharray="5 3"'
        cut = _END_LENGTH[e.head]
        stop = (end[0] - t1[0] * cut, end[1] - t1[1] * cut)
        out.append('<path d="M%s %s C%s %s %s %s %s %s" %s/>'
                   % (_f(start[0]), _f(start[1]), _f(c1[0]), _f(c1[1]), _f(c2[0]), _f(c2[1]),
                      _f(stop[0]), _f(stop[1]), attrs))
        _end(out, e.head, end, t1, colour, e.width)
        if e.label:
            if self.direction in ('down', 'up'):
                self._edge_label(labels, e.label, cx + w / 2 + _LOOP * 0.75, cy)
            else:
                self._edge_label(labels, e.label, cx, cy + h / 2 + _LOOP * 0.75)

    def _edge_label(self, labels, text, x, y):
        size = self.font_size - 1
        lines = text.split('\n')
        line_h = size * _LINE
        y0 = y - len(lines) * line_h / 2
        for i, line in enumerate(lines):
            labels.append('<text x="%s" y="%s" font-size="%s" text-anchor="middle" '
                          'fill="currentColor" stroke="%s" stroke-width="3" '
                          'stroke-linejoin="round" paint-order="stroke" '
                          'class="surface-stroke">%s</text>'
                          % (_f(x), _f(y0 + i * line_h + line_h / 2 + 0.36 * size), _f(size),
                             _SURFACE, _esc(line)))


def _unit(p, q):
    dx, dy = q[0] - p[0], q[1] - p[1]
    n = _math.hypot(dx, dy)
    return (dx / n, dy / n) if n else (0.0, 1.0)


def _curve(points, t0, t1):
    """A smooth path through the points: each piece leaves and arrives along
    the ranks' direction (t0 at the start, t1 at the end), so lines bend
    between ranks and run straight through them."""
    d = ['M%s %s' % (_f(points[0][0]), _f(points[0][1]))]
    n = len(points)
    for i in range(n - 1):
        p, q = points[i], points[i + 1]
        t = t0 if i == 0 else t1
        along = abs((q[0] - p[0]) * t[0] + (q[1] - p[1]) * t[1])
        if along < 0.05:
            along = _math.hypot(q[0] - p[0], q[1] - p[1])
        c1 = (p[0] + t[0] * along / 2, p[1] + t[1] * along / 2)
        c2 = (q[0] - t[0] * along / 2, q[1] - t[1] * along / 2)
        if abs(p[0] - q[0]) < 0.05 or abs(p[1] - q[1]) < 0.05:
            d.append('L%s %s' % (_f(q[0]), _f(q[1])))
        else:
            d.append('C%s %s %s %s %s %s' % (_f(c1[0]), _f(c1[1]), _f(c2[0]), _f(c2[1]),
                                             _f(q[0]), _f(q[1])))
    return ' '.join(d)


def _rounded(points, r=4.0):
    """A path along the points with its corners rounded."""
    d = ['M%s %s' % (_f(points[0][0]), _f(points[0][1]))]
    for i in range(1, len(points) - 1):
        p, c, q = points[i - 1], points[i], points[i + 1]
        a = min(r, _math.hypot(c[0] - p[0], c[1] - p[1]) / 2)
        b = min(r, _math.hypot(q[0] - c[0], q[1] - c[1]) / 2)
        u, v = _unit(c, p), _unit(c, q)
        d.append('L%s %s Q%s %s %s %s' % (_f(c[0] + u[0] * a), _f(c[1] + u[1] * a),
                                          _f(c[0]), _f(c[1]),
                                          _f(c[0] + v[0] * b), _f(c[1] + v[1] * b)))
    d.append('L%s %s' % (_f(points[-1][0]), _f(points[-1][1])))
    return ' '.join(d)


def _middle(points):
    """The point halfway along a route."""
    lengths = [_math.hypot(q[0] - p[0], q[1] - p[1]) for p, q in zip(points, points[1:])]
    half = sum(lengths) / 2
    for (p, q), length in zip(zip(points, points[1:]), lengths):
        if half <= length and length:
            t = half / length
            return (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)
        half -= length
    return points[-1]


def _end(out, kind, tip, t, colour, width):
    """The end of a line at `tip`, pointing along `t`."""
    if kind == 'none':
        return
    ux, uy = t
    nx, ny = -uy, ux

    def at(back, side):
        return '%s %s' % (_f(tip[0] - ux * back + nx * side), _f(tip[1] - uy * back + ny * side))

    stroke = 'stroke="%s" stroke-width="%s"' % (colour, _f(width))
    if kind == 'arrow':
        out.append('<path d="M%s L%s L%s Z" fill="%s"/>' % (at(0, 0), at(7, 3.2), at(7, -3.2),
                                                           colour))
    elif kind == 'open':
        out.append('<path d="M%s L%s L%s" fill="none" %s stroke-linejoin="round"/>'
                   % (at(7, 3.5), at(0, 0), at(7, -3.5), stroke))
    elif kind == 'triangle':
        out.append('<path d="M%s L%s L%s Z" fill="%s" class="surface" %s/>'
                   % (at(0, 0), at(9, 5), at(9, -5), _SURFACE, stroke))
    elif kind in ('diamond', 'hollow_diamond'):
        fill = ('fill="%s"' % colour) if kind == 'diamond' else ('fill="%s" class="surface"'
                                                                 % _SURFACE)
        out.append('<path d="M%s L%s L%s L%s Z" %s %s/>'
                   % (at(0, 0), at(5.5, 3.5), at(11, 0), at(5.5, -3.5), fill, stroke))
    elif kind == 'circle':
        cx, cy = tip[0] - ux * 3.5, tip[1] - uy * 3.5
        out.append('<circle cx="%s" cy="%s" r="3.5" fill="%s" class="surface" %s/>'
                   % (_f(cx), _f(cy), _SURFACE, stroke))
