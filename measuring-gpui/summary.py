"""Prints, for each section of a post of the GPUI measuring app, the main thread's work without its wait for the
layer's drawable, the graphics card's time and the refreshes with no frame, as docs/research/gpui-on-the-iphone.md
tabulates them.

Usage: python3 -I measuring-gpui/summary.py <post.json> ...
"""

import json
import sys


def spread(values):
    values = sorted(values)
    if not values:
        return "-"
    at = lambda part: values[round((len(values) - 1) * part)]
    return f"{at(0.5):.2f} ({at(0.95):.2f}, {at(0.99):.2f}, {values[-1]:.2f})"


for path in sys.argv[1:]:
    post = json.load(open(path))
    device = post["device"]
    print(f"{path}\n  {post['build']}; {device['model']} {device['system_version']}, "
          f"{device['window_points']} at {device['scale']}, {device['power_mode']}, {device['thermal_state']}")
    print(f"  launch: {json.dumps(post['launch'])[:400]}")
    print(f"  by hand: {post['by_hand']}")
    for section in post["sections"]:
        column = {name: index for index, name in enumerate(section["tick_columns"])}
        drawn = [tick for tick in section["ticks"] if tick[column["present_ms"]] is not None]
        work = [tick[column["main_thread_ms"]] - (tick[column["next_drawable_ms"]] or 0) for tick in drawn]
        card = [tick[column["graphics_card_ms"]] for tick in drawn if tick[column["graphics_card_ms"]] is not None]
        whole = [tick[column["main_thread_ms"]] - (tick[column["next_drawable_ms"]] or 0)
                 + tick[column["graphics_card_ms"]] for tick in drawn if tick[column["graphics_card_ms"]] is not None]
        wait = [tick[column["next_drawable_ms"]] for tick in drawn if tick[column["next_drawable_ms"]] is not None]
        summary = section["summary"]
        print(f"  {section['label']}")
        print(f"    frames {summary['frames']} of {summary['ticks']} ticks; glyphs {summary['glyphs'] and summary['glyphs']['median']}")
        print(f"    main thread's work, median (95, 99, slowest): {spread(work)}")
        print(f"    wait for the drawable:                        {spread(wait)}")
        print(f"    graphics card:                                {spread(card)}")
        print(f"    work and graphics card:                       {spread(whole)}")
        print(f"    refreshes with no frame presented {summary['refreshes_with_no_frame_presented']}, "
              f"skipped by the display link {summary['refreshes_the_display_link_skipped']}, "
              f"frames never presented {summary['frames_never_presented']}")
