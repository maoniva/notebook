#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct NbEditor NbEditor;

typedef struct {
  double note_ms;
  double fonts_ms;
} NbOpenTimes;

typedef struct {
  double instance_ms;
  double surface_ms;
  double adapter_ms;
  double device_ms;
  double renderer_ms;
} NbAttachTimes;

typedef struct {
  double layout_ms;
  double scene_ms;
  double acquire_ms;
  double encode_ms;
  double present_ms;
  double gpu_ms;
  uint32_t paragraphs;
  uint32_t measured_now;
  bool presented;
  uint64_t frame;
  double pill_ms;
} NbFrameTimes;

typedef struct {
  double x;
  double y;
  double width;
  double height;
  double inset_top;
  double inset_bottom;
  double settle_y;
} NbViewport;

typedef struct {
  bool hint;
  bool cache_fragments;
  bool msaa;
  bool wait_for_gpu;
} NbKnobs;

typedef struct {
  double x;
  double y;
  double width;
  double height;
} NbRect;

NbEditor *nb_editor_open(uint32_t paragraphs, float scale, float width, bool dark, NbOpenTimes *times);
void nb_editor_close(NbEditor *editor);
bool nb_editor_attach(NbEditor *editor, void *layer, uint32_t width_px, uint32_t height_px, bool every_antialiasing, NbAttachTimes *times);
bool nb_editor_attach_pill(NbEditor *editor, void *layer);
void nb_editor_resize(NbEditor *editor, uint32_t width_px, uint32_t height_px, float width);
typedef struct {
  bool visible;
  bool above;
  bool bold_on;
  NbRect rect;
  NbRect slots[4];
  NbRect layer;
  uint64_t renders;
} NbPill;

double nb_editor_render(NbEditor *editor, NbViewport viewport, NbFrameTimes *times, NbPill *pill);
void nb_editor_set_pill(NbEditor *editor, bool visible, int32_t pressed, bool debug);
void nb_editor_set_menu(NbEditor *editor, bool shown, NbRect frame);
double nb_editor_reveal_target(NbEditor *editor, NbViewport viewport, double content);
double nb_editor_caret_room(void);
double nb_editor_content_height(NbEditor *editor);
bool nb_editor_measure(NbEditor *editor, double budget_ms);
void nb_editor_set_dark(NbEditor *editor, bool dark);
void nb_editor_set_type(NbEditor *editor, float tracking, float optical_size);
void nb_editor_set_knobs(NbEditor *editor, NbKnobs knobs);
void nb_editor_set_probes(NbEditor *editor, const NbRect *rects, size_t count);
size_t nb_editor_utf16_len(NbEditor *editor);
size_t nb_editor_paragraph_count(NbEditor *editor);
size_t nb_editor_paragraph_text(NbEditor *editor, size_t index, uint8_t *buffer, size_t capacity);
bool nb_editor_paragraph_is_bold(NbEditor *editor, size_t index, size_t byte);
bool nb_editor_font_report(NbEditor *editor, size_t first, size_t count, const char *path);
size_t nb_editor_measured(NbEditor *editor);

typedef struct {
  size_t start;
  size_t end;
} NbRange;

typedef struct {
  size_t offset;
  bool upstream;
} NbCaret;

typedef struct {
  size_t anchor;
  size_t focus;
  bool upstream;
  bool has_marked;
  NbRange marked;
} NbSelection;

typedef struct {
  NbRect rect;
  bool rtl;
  bool contains_start;
  bool contains_end;
} NbSelectionRect;

typedef struct {
  bool changed;
  bool new_group;
} NbChange;

enum { NB_EDIT_TYPING = 0, NB_EDIT_COMPOSE = 1, NB_EDIT_REPLACE = 2, NB_EDIT_OTHER = 3 };
enum { NB_MOVE_RIGHT = 0, NB_MOVE_LEFT = 1, NB_MOVE_UP = 2, NB_MOVE_DOWN = 3 };

NbChange nb_editor_insert(NbEditor *editor, const uint16_t *text, size_t length);
NbChange nb_editor_replace(NbEditor *editor, NbRange range, const uint16_t *text, size_t length, uint8_t kind);
NbChange nb_editor_delete_backward(NbEditor *editor);
NbChange nb_editor_set_marked(NbEditor *editor, const uint16_t *text, size_t length, NbRange selected);
void nb_editor_unmark(NbEditor *editor);
NbChange nb_editor_toggle_bold(NbEditor *editor);
bool nb_editor_is_bold(NbEditor *editor);
bool nb_editor_undo(NbEditor *editor);
bool nb_editor_redo(NbEditor *editor);
void nb_editor_close_undo_group(NbEditor *editor);
NbSelection nb_editor_selection(NbEditor *editor);
void nb_editor_select(NbEditor *editor, size_t anchor, size_t focus, bool upstream);
size_t nb_editor_text(NbEditor *editor, NbRange range, uint16_t *buffer, size_t capacity);
size_t nb_editor_clamp(NbEditor *editor, size_t offset);
size_t nb_editor_grapheme_before(NbEditor *editor, size_t offset);
size_t nb_editor_grapheme_after(NbEditor *editor, size_t offset);
NbRect nb_editor_caret_rect(NbEditor *editor, NbCaret caret);
size_t nb_editor_selection_rects(NbEditor *editor, NbRange range, NbSelectionRect *buffer, size_t capacity);
NbCaret nb_editor_closest(NbEditor *editor, double x, double y);
NbCaret nb_editor_move(NbEditor *editor, NbCaret from, uint8_t direction);
NbRange nb_editor_line_bounds(NbEditor *editor, NbCaret caret);
bool nb_editor_is_rtl(NbEditor *editor, size_t offset);

typedef struct {
  uint64_t frame;
  double ms;
} NbGpuSample;

typedef struct {
  NbRange range;
  NbRect rect;
} NbLine;

size_t nb_editor_gpu_samples(NbEditor *editor, NbGpuSample *buffer, size_t capacity);
NbRange nb_editor_visible(NbEditor *editor);
bool nb_editor_spelling_fresh(NbEditor *editor, size_t paragraph);
void nb_editor_set_misspelled(NbEditor *editor, size_t paragraph, const NbRange *ranges, size_t count);
size_t nb_editor_misspelled_count(NbEditor *editor, size_t paragraph);
size_t nb_editor_paragraph_start(NbEditor *editor, size_t paragraph);
size_t nb_editor_paragraph_of(NbEditor *editor, size_t offset);
size_t nb_editor_line_count(NbEditor *editor);
size_t nb_editor_line_at(NbEditor *editor, double y);
bool nb_editor_line(NbEditor *editor, size_t number, NbLine *line);
