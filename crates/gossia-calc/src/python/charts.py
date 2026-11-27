# The built-in chart types (DESIGN.md, Reports, "Chart functions"): bar,
# line, pie, scatter, Sankey, map and graph (the graph is drawn with
# gossia.diagram, which lays out boxes and arrows for a chart of your own
# too). Each is a function that takes the data to draw and
# returns SVG, as a chart type of your own does; copy one as the start of a
# new chart type in a module of the workbook:
#
#     @chart("Funnel")
#     def funnel(stages, counts, title=None, *, width, height):
#         ...
#         return svg_text
#
# A report passes `width` and `height`, the size of the chart in points.
# The parameters before them are the boxes on the chart's property page; one
# with a default may be left empty.
#
# The chart's Text colour and Fill colour reach the SVG through a style
# sheet the report adds: the root element's `color` is the text colour, so
# draw text and lines in `currentColor`; an element of class `background`
# is made transparent when the chart has a fill (the report paints it
# behind); one of class `surface` is filled with the fill colour and one of
# class `surface-stroke` stroked with it (holes, gaps and rings that show
# the background through).

import math as _math

# The colours of the series, in order (never cycled: a ninth series is an
# error). The rest of the chart is drawn in the text colour (lighter for
# what matters less) on the surface, for the light page of a report unless
# the chart has colours of its own.
_SERIES = ['#2a78d6', '#eb6834', '#1baf7a', '#eda100',
           '#e87ba4', '#008300', '#6250d6', '#e34948']
_SURFACE = '#fcfcfb'
_INK = '#0b0b0b'
_TEXT = 'currentColor'
_MUTED = 'muted'
_GRID = 'stroke="currentColor" stroke-opacity="0.16"'
_BASELINE = 'stroke="currentColor" stroke-opacity="0.6"'
_RING = 'stroke="%s" class="surface-stroke"' % _SURFACE
_FONT = 'Inter'


def _esc(text):
    return (str(text).replace('&', '&amp;').replace('<', '&lt;')
            .replace('>', '&gt;').replace('"', '&quot;'))


def _number(value, what):
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise TypeError('%s must be numbers, not %r' % (what, value))
    if value != value or value in (float('inf'), float('-inf')):
        raise TypeError('%s must be finite numbers' % what)
    return float(value)


def _label(value):
    if value is None:
        return ''
    if hasattr(value, 'isoformat'):
        return value.isoformat()
    if isinstance(value, float) and value == int(value):
        return str(int(value))
    return str(value)


def _list(values, what):
    # A node of a tab, or a list with nodes in it, as plain values.
    values = PLAIN(values)
    if isinstance(values, (str, bytes, dict)):
        raise TypeError('%s must be a list' % what)
    try:
        return list(values)
    except TypeError:
        raise TypeError('%s must be a list' % what) from None


def _series(values, series, what='values'):
    """The values as a list of series, each a list of numbers, with their
    names: `values` is one list of numbers, or a list of lists."""
    values = _list(values, what)
    if values and all(isinstance(v, (list, tuple)) for v in values):
        lists = [[_number(x, what) for x in _list(v, what)] for v in values]
    else:
        lists = [[_number(x, what) for x in values]]
    if series is None:
        names = [None] if len(lists) == 1 else ['Series %d' % (i + 1) for i in range(len(lists))]
    else:
        names = [_label(n) for n in _list(series, 'series')]
        if len(names) != len(lists):
            raise ValueError('there are %d names in series for %d series' % (len(names), len(lists)))
    if len(lists) > len(_SERIES):
        raise ValueError('a chart shows at most %d series' % len(_SERIES))
    return lists, names


def _nice(lo, hi, count=5):
    """Round ticks from lo to hi, about `count` of them."""
    if lo == hi:
        lo, hi = (lo - 1, hi + 1) if lo == 0 else (min(0.0, lo), max(0.0, hi))
    raw = (hi - lo) / max(count, 1)
    power = 10 ** _math.floor(_math.log10(raw))
    step = power
    for m in (1, 2, 2.5, 5, 10):
        if m * power >= raw:
            step = m * power
            break
    start = _math.floor(lo / step) * step
    end = _math.ceil(hi / step) * step
    ticks = []
    t = start
    while t <= end + step / 2:
        ticks.append(round(t, 10))
        t += step
    return ticks


def _tick_text(t):
    if t == int(t):
        n = int(t)
        return '{:,}'.format(n) if abs(n) >= 10000 else str(n)
    return ('%.6g' % t)


def _text_width(text, size):
    # Close enough for Inter to keep labels apart.
    return len(text) * size * 0.55


class _Svg:
    # Made by _new_svg: a module may not define double-underscore methods.
    def add(self, part):
        self.parts.append(part)

    def text(self, x, y, text, size=9, anchor='start', color=_MUTED, weight=None):
        w = ' font-weight="%s"' % weight if weight else ''
        fill = 'fill="currentColor" fill-opacity="0.72"' if color == _MUTED else 'fill="%s"' % color
        self.add('<text x="%.1f" y="%.1f" font-size="%g" text-anchor="%s" %s%s>%s</text>'
                 % (x, y, size, anchor, fill, w, _esc(text)))

    def label(self, x, y, name, extra, anchor='start'):
        # A name with a value after it in lighter text, with a ring of the
        # surface so it reads over what is behind it.
        self.add('<text x="%.1f" y="%.1f" font-size="9" text-anchor="%s" fill="currentColor" '
                 'stroke="%s" stroke-width="3" stroke-linejoin="round" paint-order="stroke" '
                 'class="surface-stroke">%s <tspan fill-opacity="0.72">%s</tspan></text>'
                 % (x, y, anchor, _SURFACE, _esc(name), _esc(extra)))

    def done(self):
        return ('<svg xmlns="http://www.w3.org/2000/svg" width="%g" height="%g" '
                'viewBox="0 0 %g %g" font-family="%s" color="%s">'
                % (self.width, self.height, self.width, self.height, _FONT, _INK)
                + '<rect width="100%%" height="100%%" fill="%s" class="background"/>' % _SURFACE
                + ''.join(self.parts) + '</svg>')


def _new_svg(width, height):
    svg = _Svg()
    svg.width = float(width)
    svg.height = float(height)
    svg.parts = []
    return svg


def _frame(width, height, title, names):
    """The chart with its title and legend, and the box left for the plot:
    left, top, right, bottom."""
    svg = _new_svg(width, height)
    top = 8.0
    if title:
        svg.text(8, top + 11, title, size=11, color=_TEXT, weight='600')
        top += 18
    shown = [n for n in names if n]
    if len(names) > 1 and shown:
        x = 8.0
        for i, name in enumerate(names):
            svg.add('<rect x="%.1f" y="%.1f" width="8" height="8" rx="2" fill="%s"/>'
                    % (x, top + 2, _SERIES[i]))
            svg.text(x + 11, top + 9, name, size=9, color=_TEXT)
            x += 11 + _text_width(name, 9) + 12
        top += 16
    return svg, (8.0, top + 4, width - 8.0, height - 6.0)


def _value_axis(svg, ticks, left, top, right, bottom, horizontal=False):
    """Grid lines and tick labels; returns the place of a value."""
    lo, hi = ticks[0], ticks[-1]
    if horizontal:
        def place(v):
            return left + (v - lo) / (hi - lo) * (right - left)
        for t in ticks:
            x = place(t)
            svg.add('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" %s stroke-width="1"/>'
                    % (x, top, x, bottom, _GRID))
            svg.text(x, bottom + 11, _tick_text(t), anchor='middle')
    else:
        def place(v):
            return bottom - (v - lo) / (hi - lo) * (bottom - top)
        for t in ticks:
            y = place(t)
            svg.add('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" %s stroke-width="1"/>'
                    % (left, y, right, y, _GRID))
            svg.text(left - 4, y + 3, _tick_text(t), anchor='end')
    return place


def _bar_path(x, y0, y1, w, horizontal):
    """A bar from y0 (the baseline) to y1, square at the baseline and with
    rounded corners at its end."""
    r = min(4.0, w / 2, abs(y1 - y0))
    if horizontal:
        # x is the top of the bar, y the value axis.
        x0, x1, top, h = y0, y1, x, w
        if x1 >= x0:
            return ('M%.1f %.1f H%.1f Q%.1f %.1f %.1f %.1f V%.1f Q%.1f %.1f %.1f %.1f H%.1f Z'
                    % (x0, top, x1 - r, x1, top, x1, top + r, top + h - r,
                       x1, top + h, x1 - r, top + h, x0))
        return ('M%.1f %.1f H%.1f Q%.1f %.1f %.1f %.1f V%.1f Q%.1f %.1f %.1f %.1f H%.1f Z'
                % (x0, top, x1 + r, x1, top, x1, top + r, top + h - r,
                   x1, top + h, x1 + r, top + h, x0))
    if y1 <= y0:
        return ('M%.1f %.1f V%.1f Q%.1f %.1f %.1f %.1f H%.1f Q%.1f %.1f %.1f %.1f V%.1f Z'
                % (x, y0, y1 + r, x, y1, x + r, y1, x + w - r,
                   x + w, y1, x + w, y1 + r, y0))
    return ('M%.1f %.1f V%.1f Q%.1f %.1f %.1f %.1f H%.1f Q%.1f %.1f %.1f %.1f V%.1f Z'
            % (x, y0, y1 - r, x, y1, x + r, y1, x + w - r,
               x + w, y1, x + w, y1 - r, y0))


@chart("Bar")
def bar_chart(labels, values, title=None, series=None, horizontal=False, *, width, height):
    """Bars for each label: one bar, or with values a list of lists, one for
    each series side by side. `series` names the series for the legend."""
    labels = [_label(l) for l in _list(labels, 'labels')]
    lists, names = _series(values, series)
    for v in lists:
        if len(v) != len(labels):
            raise ValueError('there are %d values for %d labels' % (len(v), len(labels)))
    svg, (left, top, right, bottom) = _frame(width, height, title, names)
    every = [x for v in lists for x in v] or [0.0]
    ticks = _nice(min(0.0, min(every)), max(0.0, max(every)))
    if horizontal:
        left += max([_text_width(l, 9) for l in labels] or [0]) + 6
        bottom -= 14
    else:
        left += max(_text_width(_tick_text(t), 9) for t in ticks) + 6
        bottom -= 14
    place = _value_axis(svg, ticks, left, top, right, bottom, horizontal)
    n = max(len(labels), 1)
    span = (bottom - top) if horizontal else (right - left)
    band = span / n
    group = min(band * 0.7, 24.0 * len(lists) + 2 * (len(lists) - 1))
    bar = (group - 2 * (len(lists) - 1)) / len(lists)
    zero = place(0.0)
    for i, label in enumerate(labels):
        start = (top if horizontal else left) + band * i + (band - group) / 2
        for k, v in enumerate(lists):
            x = start + k * (bar + 2)
            svg.add('<path d="%s" fill="%s"/>'
                    % (_bar_path(x, zero, place(v[i]), bar, horizontal), _SERIES[k]))
        mid = (top if horizontal else left) + band * (i + 0.5)
        if horizontal:
            svg.text(left - 6, mid + 3, label, anchor='end')
        elif _text_width(label, 9) <= band or n <= 12:
            svg.text(mid, bottom + 12, label, anchor='middle')
    # The baseline, at zero.
    line = (zero, top, zero, bottom) if horizontal else (left, zero, right, zero)
    svg.add('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" %s stroke-width="1"/>'
            % (line + (_BASELINE,)))
    return svg.done()


@chart("Line")
def line_chart(labels, values, title=None, series=None, *, width, height):
    """A line through the values at each label (dates or text, in order):
    one line, or with values a list of lists, one for each series."""
    labels = [_label(l) for l in _list(labels, 'labels')]
    lists, names = _series(values, series)
    for v in lists:
        if len(v) != len(labels):
            raise ValueError('there are %d values for %d labels' % (len(v), len(labels)))
    svg, (left, top, right, bottom) = _frame(width, height, title, names)
    every = [x for v in lists for x in v] or [0.0]
    lo, hi = min(every), max(every)
    ticks = _nice(lo if lo < 0 or lo > hi * 0.5 else 0.0, hi)
    left += max(_text_width(_tick_text(t), 9) for t in ticks) + 6
    bottom -= 14
    place = _value_axis(svg, ticks, left, top, right, bottom)
    n = len(labels)
    # Room for half of the first and the last label, and the end marker.
    widest = max([_text_width(l, 9) for l in labels] or [0])
    inner_left = left + max(6.0, min(widest, _text_width(labels[0], 9) if labels else 0) / 2)
    inner_right = right - max(6.0, _text_width(labels[-1], 9) / 2 if labels else 0)
    step = (inner_right - inner_left) / max(n - 1, 1)

    def x_of(i):
        return inner_left + step * i if n > 1 else (left + right) / 2

    shown = max(1, int(_math.ceil(max([_text_width(l, 9) for l in labels] or [1]) / max(step, 1) * 1.3)))
    for i, label in enumerate(labels):
        if i % shown == 0:
            svg.text(x_of(i), bottom + 12, label, anchor='middle')
    for k, v in enumerate(lists):
        points = ' '.join('%.1f,%.1f' % (x_of(i), place(y)) for i, y in enumerate(v))
        svg.add('<polyline points="%s" fill="none" stroke="%s" stroke-width="2" '
                'stroke-linejoin="round" stroke-linecap="round"/>' % (points, _SERIES[k]))
        if v:
            svg.add('<circle cx="%.1f" cy="%.1f" r="4" fill="%s" %s stroke-width="2"/>'
                    % (x_of(len(v) - 1), place(v[-1]), _SERIES[k], _RING))
    return svg.done()


@chart("Pie")
def pie_chart(labels, values, title=None, donut=True, *, width, height):
    """A slice for each label, as its share of the total, with a legend.
    Values must not be negative. With more labels than there are colours,
    the largest keep their slices and the rest are one slice, Other."""
    labels = [_label(l) for l in _list(labels, 'labels')]
    values = [_number(v, 'values') for v in _list(values, 'values')]
    if len(values) != len(labels):
        raise ValueError('there are %d values for %d labels' % (len(values), len(labels)))
    if any(v < 0 for v in values):
        raise ValueError('a pie cannot show a negative value')
    fills = ['fill="%s"' % c for c in _SERIES[:len(values)]]
    if len(values) > len(_SERIES):
        kept = len(_SERIES) - 1
        largest = sorted(range(len(values)), key=lambda i: -values[i])
        shown = sorted(largest[:kept])
        rest = sum(values[i] for i in largest[kept:])
        labels = [labels[i] for i in shown] + ['Other']
        values = [values[i] for i in shown] + [rest]
        # Other is no series, so it has no series colour: a grey of the text.
        fills = fills[:kept] + ['fill="currentColor" fill-opacity="0.35"']
    svg, (left, top, right, bottom) = _frame(width, height, title, [])
    total = sum(values)
    legend_w = max([_text_width('%s  %d%%' % (l, 100), 9) for l in labels] or [0]) + 20
    r = max(4.0, min((right - left - legend_w) / 2 - 8, (bottom - top) / 2))
    cx, cy = left + r, (top + bottom) / 2
    angle = -_math.pi / 2
    for i, v in enumerate(values):
        if total <= 0 or v == 0:
            continue
        sweep = v / total * 2 * _math.pi
        if sweep >= 2 * _math.pi - 1e-9:
            svg.add('<circle cx="%.1f" cy="%.1f" r="%.1f" %s/>' % (cx, cy, r, fills[i]))
        else:
            x0, y0 = cx + r * _math.cos(angle), cy + r * _math.sin(angle)
            x1, y1 = cx + r * _math.cos(angle + sweep), cy + r * _math.sin(angle + sweep)
            svg.add('<path d="M%.1f %.1f L%.1f %.1f A%.1f %.1f 0 %d 1 %.1f %.1f Z" %s '
                    '%s stroke-width="2" stroke-linejoin="round"/>'
                    % (cx, cy, x0, y0, r, r, 1 if sweep > _math.pi else 0, x1, y1,
                       fills[i], _RING))
        angle += sweep
    if donut:
        svg.add('<circle cx="%.1f" cy="%.1f" r="%.1f" fill="%s" class="surface"/>'
                % (cx, cy, r * 0.58, _SURFACE))
        svg.text(cx, cy + 4, _tick_text(round(total, 2)), size=11, anchor='middle', color=_TEXT,
                 weight='600')
    y = cy - len(labels) * 8 + 8
    x = cx + r + 16
    for i, (label, v) in enumerate(zip(labels, values)):
        share = '%d%%' % round(v / total * 100) if total > 0 else ''
        svg.add('<rect x="%.1f" y="%.1f" width="8" height="8" rx="2" %s/>'
                % (x, y - 7, fills[i]))
        svg.text(x + 12, y, label, color=_TEXT)
        svg.text(x + 12 + _text_width(label, 9) + 6, y, share)
        y += 16
    return svg.done()


@chart("Scatter")
def scatter_chart(x, y, title=None, labels=None, *, width, height):
    """A dot for each pair of x and y (numbers), with its label beside it
    when labels are given."""
    xs = [_number(v, 'x') for v in _list(x, 'x')]
    ys = [_number(v, 'y') for v in _list(y, 'y')]
    if len(xs) != len(ys):
        raise ValueError('there are %d values of x for %d of y' % (len(xs), len(ys)))
    names = [_label(l) for l in _list(labels, 'labels')] if labels is not None else []
    svg, (left, top, right, bottom) = _frame(width, height, title, [])
    yt = _nice(min(ys or [0.0]), max(ys or [1.0]))
    xt = _nice(min(xs or [0.0]), max(xs or [1.0]))
    left += max(_text_width(_tick_text(t), 9) for t in yt) + 6
    bottom -= 14
    place_y = _value_axis(svg, yt, left, top, right, bottom)
    lo, hi = xt[0], xt[-1]

    def place_x(v):
        return left + (v - lo) / (hi - lo) * (right - left)

    for t in xt:
        svg.text(place_x(t), bottom + 12, _tick_text(t), anchor='middle')
    for i, (a, b) in enumerate(zip(xs, ys)):
        px, py = place_x(a), place_y(b)
        svg.add('<circle cx="%.1f" cy="%.1f" r="4" fill="%s" %s stroke-width="2"/>'
                % (px, py, _SERIES[0], _RING))
        if i < len(names) and names[i]:
            svg.text(px + 6, py - 4, names[i], size=8)
    return svg.done()


@chart("Map")
def map_chart(longitudes, latitudes, labels=None, title=None, *, width, height):
    """A dot at each place, given by its longitude and latitude in degrees,
    on an outline of the world's land and countries (Natural Earth, 1:110m),
    with its label beside it when labels are given. The map shows the places
    with room around them, or the whole world when there are none."""
    xs = [_number(v, 'longitudes') for v in _list(longitudes, 'longitudes')]
    ys = [_number(v, 'latitudes') for v in _list(latitudes, 'latitudes')]
    if len(xs) != len(ys):
        raise ValueError('there are %d longitudes for %d latitudes' % (len(xs), len(ys)))
    for x in xs:
        if not -180.0 <= x <= 180.0:
            raise ValueError('a longitude is from -180 to 180 degrees, not %s' % _tick_text(x))
    for y in ys:
        if not -90.0 <= y <= 90.0:
            raise ValueError('a latitude is from -90 to 90 degrees, not %s' % _tick_text(y))
    names = [_label(l) for l in _list(labels, 'labels')] if labels is not None else []
    plt = _pyplot
    plt.clear()
    plt.figure(width=width, height=height)
    ax = plt.gca()
    ax.world()
    if xs:
        # The world outline shows the places with room around them.
        ax.scatter(xs, ys, s=30, color=_SERIES[0], edgecolors=_SURFACE, linewidths=1.5)
        for x, y, name in zip(xs, ys, names):
            if name:
                ax.annotate(name, (x, y), xytext=(5, 4), textcoords='offset points', fontsize=8)
    ax.set_axis_off()
    if title is not None:
        ax.set_title(_label(title))
    return plt.svg()


@chart("Sankey")
def sankey_chart(sources, targets, values, title=None, *, width, height):
    """Flows from each source to its target, as bands as thick as their
    values: sources, targets and values are lists of the same length, one
    flow at each place. A name can be the target of one flow and the source
    of others; flows lead on, never round in a circle."""
    froms = [_label(s) for s in _list(sources, 'sources')]
    tos = [_label(t) for t in _list(targets, 'targets')]
    amounts = [_number(v, 'values') for v in _list(values, 'values')]
    if not len(froms) == len(tos) == len(amounts):
        raise ValueError('there are %d sources, %d targets and %d values; they go together, '
                         'one flow at each place' % (len(froms), len(tos), len(amounts)))
    names = []
    index = {}

    def node(name):
        if name not in index:
            index[name] = len(names)
            names.append(name)
        return index[name]

    flows = []
    for a, b, v in zip(froms, tos, amounts):
        if v < 0:
            raise ValueError('a flow cannot be negative: %s to %s is %s' % (a, b, _tick_text(v)))
        if a == b:
            raise ValueError('%s flows to itself' % a)
        i, j = node(a), node(b)
        if v > 0:
            flows.append((i, j, v))
    n = len(names)
    outs = [[] for _ in range(n)]
    ins = [[] for _ in range(n)]
    for k, (i, j, v) in enumerate(flows):
        outs[i].append(k)
        ins[j].append(k)

    # Columns: the longest way from a start; the ends all in the last column.
    column = [0] * n
    waiting = [len(ins[i]) for i in range(n)]
    ready = [i for i in range(n) if waiting[i] == 0]
    done = 0
    while ready:
        i = ready.pop(0)
        done += 1
        for k in outs[i]:
            j = flows[k][1]
            column[j] = max(column[j], column[i] + 1)
            waiting[j] -= 1
            if waiting[j] == 0:
                ready.append(j)
    if done < n:
        raise ValueError('the flows go round in a circle; a Sankey diagram shows flows that '
                         'lead on, never back')
    last = max(column or [0])
    for i in range(n):
        if ins[i] and not outs[i]:
            column[i] = last
    value = [max(sum(flows[k][2] for k in ins[i]), sum(flows[k][2] for k in outs[i]))
             for i in range(n)]

    svg, (left, top, right, bottom) = _frame(width, height, title, [])
    bar = 6.0
    span = bottom - top
    columns = [[i for i in range(n) if column[i] == c] for c in range(last + 1)]
    gap = min([8.0] + [span * 0.4 / (len(c) - 1) for c in columns if len(c) > 1])
    scales = [(span - gap * (len(c) - 1)) / sum(value[i] for i in c)
              for c in columns if c and sum(value[i] for i in c) > 0]
    ky = max(0.0, min(scales)) if scales else 0.0

    def x_of(c):
        return left + (right - left - bar) * c / last if last else left

    y0 = [0.0] * n
    sy = {}
    ty = {}

    def stack():
        for members in columns:
            used = sum(value[i] * ky for i in members) + gap * max(len(members) - 1, 0)
            y = top + (span - used) / 2
            for i in members:
                y0[i] = y
                y += value[i] * ky + gap
        # The bands, stacked at each end in the order of the other end.
        for i in range(n):
            outs[i].sort(key=lambda k: (y0[flows[k][1]], flows[k][1]))
            ins[i].sort(key=lambda k: (y0[flows[k][0]], flows[k][0]))
            at = y0[i]
            for k in outs[i]:
                sy[k] = at
                at += flows[k][2] * ky
            at = y0[i]
            for k in ins[i]:
                ty[k] = at
                at += flows[k][2] * ky

    def middle(i, ends, mine):
        # Where the bands of a node meet the other column, on average.
        total = sum(flows[k][2] for k in ends)
        if not total:
            return y0[i] + value[i] * ky / 2
        return sum((mine[k] + flows[k][2] * ky / 2) * flows[k][2] for k in ends) / total

    # In order of the flows' places at their other end, a few times over:
    # fewer bands cross.
    stack()
    for _ in range(4):
        for c in range(1, last + 1):
            columns[c].sort(key=lambda i: middle(i, ins[i], sy))
        stack()
        for c in range(last - 1, -1, -1):
            columns[c].sort(key=lambda i: middle(i, outs[i], ty))
        stack()

    # A colour for each name that flows on, in order, when there are few
    # enough; otherwise the flows are in the text colour.
    starts = [i for i in range(n) if outs[i]]
    colour = {}
    if len(starts) <= len(_SERIES):
        for pos, i in enumerate(starts):
            colour[i] = _SERIES[pos]

    def paint(i, opacity):
        if i in colour:
            return 'fill="%s" fill-opacity="%g"' % (colour[i], opacity)
        return 'fill="currentColor" fill-opacity="%g"' % (opacity * 0.5)

    for k, (i, j, v) in enumerate(flows):
        t = v * ky
        x0 = x_of(column[i]) + bar
        x1 = x_of(column[j])
        xm = (x0 + x1) / 2
        a, b = sy[k], ty[k]
        svg.add('<path d="M%.1f %.1f C%.1f %.1f %.1f %.1f %.1f %.1f L%.1f %.1f '
                'C%.1f %.1f %.1f %.1f %.1f %.1f Z" %s/>'
                % (x0, a, xm, a, xm, b, x1, b, x1, b + t, xm, b + t, xm, a + t, x0, a + t,
                   paint(i, 0.38)))
    for i in range(n):
        h = max(value[i] * ky, 1.0)
        svg.add('<rect x="%.1f" y="%.1f" width="%g" height="%.1f" rx="1" %s/>'
                % (x_of(column[i]), y0[i], bar, h, paint(i, 1)))
    # A label beside each node with room for it: on the right, but the last
    # column on the left.
    for i in range(n):
        h = value[i] * ky
        if h + gap < 9:
            continue
        x = x_of(column[i])
        end = column[i] == last and last > 0
        svg.label(x - 4 if end else x + bar + 4, y0[i] + h / 2 + 3, names[i],
                  _tick_text(round(value[i], 2)), 'end' if end else 'start')
    return svg.done()


def _optional(values, what, count, goes_with):
    """An optional list with one entry for each of `goes_with`."""
    if values is None:
        return None
    values = _list(values, what)
    if len(values) != count:
        raise ValueError('there are %d %s for %d %s; they go together, one each'
                         % (len(values), what, count, goes_with))
    return values


@chart("Graph")
def graph_chart(sources, targets, edge_labels=None, nodes=None, node_labels=None,
                node_groups=None, direction="down", title=None, *, width, height):
    """A box for each name and an arrow from each source to its target,
    laid out in ranks along the arrows. sources and targets are lists of the
    same length, one arrow at each place; edge_labels go with them. nodes
    lists names to show (boxes without arrows too) in the order wanted;
    node_labels (the text shown in place of the name) and node_groups (which
    colour the boxes, with a legend) go with nodes, one each. direction is
    down, right, up or left."""
    froms = [_label(s) for s in _list(sources, 'sources')]
    tos = [_label(t) for t in _list(targets, 'targets')]
    if len(froms) != len(tos):
        raise ValueError('there are %d sources and %d targets; they go together, one arrow '
                         'at each place' % (len(froms), len(tos)))
    for name in froms + tos:
        if name == '':
            raise ValueError('a source or target is empty')
    texts = _optional(edge_labels, 'edge labels', len(froms), 'arrows')
    names = None
    if nodes is not None:
        names = [_label(n) for n in _list(nodes, 'nodes')]
        seen = set()
        for name in names:
            if name in seen:
                raise ValueError('%s is in nodes twice' % name)
            seen.add(name)
    for given, what in ((node_labels, 'node_labels'), (node_groups, 'node_groups')):
        if given is not None and names is None:
            raise ValueError('%s go with nodes, one each; give nodes too' % what)
    shown = _optional(node_labels, 'node labels', len(names or []), 'nodes')
    groups = _optional(node_groups, 'node groups', len(names or []), 'nodes')
    colours = {}
    legend = []
    if groups is not None:
        for g in groups:
            g = _label(g)
            if g and g not in colours:
                if len(colours) == len(_SERIES):
                    raise ValueError('a graph has at most %d groups' % len(_SERIES))
                colours[g] = _SERIES[len(colours)]
                legend.append((g, colours[g]))
    d = _diagram.Diagram(direction=direction)
    for i, name in enumerate(names or []):
        label = _label(shown[i]) if shown is not None and shown[i] is not None else None
        colour = colours.get(_label(groups[i])) if groups is not None else None
        d.node(name, label, colour=colour)
    for k, (a, b) in enumerate(zip(froms, tos)):
        text = texts[k] if texts is not None else None
        d.edge(a, b, label=None if text is None or _label(text) == '' else _label(text))
    return d.svg(width, height, title=title, legend=legend if len(legend) > 1 else None)


def _yes(value):
    """A yes/no entry: true, a non-zero number, or yes/true/y/1 as text."""
    value = PLAIN(value)
    if isinstance(value, str):
        return value.strip().lower() in ('yes', 'y', 'true', '1')
    return bool(value)


def _initials(name):
    words = [w for w in name.replace('-', ' ').split() if w[:1].isalnum()]
    if not words:
        return ''
    if len(words) == 1:
        return words[0][:1].upper()
    return (words[0][:1] + words[-1][:1]).upper()


@chart("Org chart")
def org_chart(ids, manager_ids, names, titles=None, photos=None, departments=None,
              vacant=None, root=None, depth=None, title=None, *, width, height):
    """An organisation chart: a box for each person under their manager.
    ids, manager_ids and names are lists with one entry per person; a person
    whose manager is empty (or not in ids) is at the top. titles (a second
    line), photos (data: URIs; initials where one is missing), departments
    (colours, with a legend) and vacant (yes/no) are optional lists, one
    entry each. root draws only the people under that id; depth stops that
    many levels below the top, showing how many people are not drawn."""
    keys = [_label(i) for i in _list(ids, 'ids')]
    count = len(keys)
    bosses = _optional(manager_ids, 'manager ids', count, 'ids')
    if bosses is None:
        raise TypeError('manager_ids must be a list')
    bosses = [_label(m) for m in bosses]
    people = _optional(names, 'names', count, 'ids')
    if people is None:
        raise TypeError('names must be a list')
    people = [_label(n) for n in people]
    jobs = _optional(titles, 'titles', count, 'ids')
    faces = _optional(photos, 'photos', count, 'ids')
    teams = _optional(departments, 'departments', count, 'ids')
    empty = _optional(vacant, 'vacant entries', count, 'ids')
    index = {}
    for i, key in enumerate(keys):
        if key == '':
            raise ValueError('an id is empty (entry %d)' % (i + 1))
        if key in index:
            raise ValueError('the id %s is used twice' % key)
        index[key] = i
    parent = [index.get(b, -1) if b != key else -2 for b, key in zip(bosses, keys)]
    for i, p in enumerate(parent):
        if p == -2:
            raise ValueError('%s is their own manager' % keys[i])
    # Managers that go round in a circle.
    state = [0] * count
    for start in range(count):
        path = []
        i = start
        while i >= 0 and state[i] == 0:
            state[i] = 1
            path.append(i)
            i = parent[i]
        if i >= 0 and state[i] == 1:
            ring = path[path.index(i):]
            raise ValueError('the managers go round in a circle: %s'
                             % ' → '.join(keys[j] for j in ring + [i]))
        for j in path:
            state[j] = 2
    children = [[] for _ in range(count)]
    tops = []
    for i, p in enumerate(parent):
        (children[p] if p >= 0 else tops).append(i)
    if root is not None:
        r = _label(root)
        if r not in index:
            raise ValueError('the root %s is not one of the ids' % r)
        tops = [index[r]]
    if depth is not None:
        depth = PLAIN(depth)
        if isinstance(depth, bool) or not isinstance(depth, (int, float))                 or depth != int(depth) or depth < 0:
            raise ValueError('depth is a whole number of levels, 0 or more')
        depth = int(depth)
    colours = {}
    legend = []
    if teams is not None:
        for t in teams:
            t = _label(t)
            if t and t not in colours:
                if len(colours) == len(_SERIES):
                    raise ValueError('an org chart has at most %d departments'
                                     % len(_SERIES))
                colours[t] = _SERIES[len(colours)]
                legend.append((t, colours[t]))

    def below(i):
        n, stack = 0, list(children[i])
        while stack:
            j = stack.pop()
            n += 1
            stack.extend(children[j])
        return n

    d = _diagram.Diagram(layout='tree', stack_leaves=True, rank_gap=28)
    order = []
    stack = [(i, 0) for i in reversed(tops)]
    while stack:
        i, level = stack.pop()
        order.append(i)
        if depth is not None and level >= depth:
            continue
        stack.extend((j, level + 1) for j in reversed(children[i]))
    shown = set(order)
    for i in order:
        is_vacant = empty is not None and _yes(empty[i])
        sub = []
        if jobs is not None and _label(jobs[i]):
            sub.append(_label(jobs[i]))
        hidden = 0 if all(j in shown for j in children[i]) else below(i)
        if hidden:
            sub.append('+%d' % hidden)
        colour = colours.get(_label(teams[i])) if teams is not None else None
        image = badge = None
        if faces is not None:
            face = _label(faces[i])
            if face:
                image = face
            elif not is_vacant:
                badge = _initials(people[i])
        d.node(keys[i], 'Vacant' if is_vacant else people[i], subtitle=sub or None,
               colour=colour, image=image, badge=badge, dashed=is_vacant)
    for i in order:
        if parent[i] >= 0 and parent[i] in shown and i not in tops:
            d.edge(keys[parent[i]], keys[i], head='none')
    return d.svg(width, height, title=title, legend=legend if len(legend) > 1 else None)
