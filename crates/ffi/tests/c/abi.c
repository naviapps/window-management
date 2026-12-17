#ifdef NDEBUG
#undef NDEBUG
#endif
#ifdef __APPLE__
#if __has_include(<CWindowManagement/window_management.h>)
#include <CWindowManagement/window_management.h>
#endif
#endif
#ifndef WINDOW_MANAGEMENT_ABI_VERSION
#include "window_management.h"
#endif
#include <assert.h>
#include <float.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void check_canonical_filter(void) {
    const uint8_t input[] = "{\"includedWindowIdentifiers\":[42,18446744073709551615],"
                            "\"includedOwnerProcessIdentifiers\":[12,-9223372036854775808],"
                            "\"excludedOwnerApplicationIdentifiers\":[\"\"]}";
    const uint8_t canonical[] =
        "{\"includedOwnerApplicationIdentifiers\":[],"
        "\"includedOwnerProcessIdentifiers\":[-9223372036854775808,12],"
        "\"includedWindowIdentifiers\":[42,18446744073709551615],"
        "\"excludedOwnerApplicationIdentifiers\":[\"\"],\"excludedOwnerProcessIdentifiers\":[],"
        "\"excludedWindowIdentifiers\":[]}";
    WindowManagementJson *json = NULL;
    WindowManagementWindowFilter *filter =
        window_management_window_filter_compile(input, sizeof input - 1, &json);
    assert(filter);
    WindowManagementJsonView view = window_management_json_view(json);
    assert(view.code == 0 && view.data && view.length == sizeof canonical - 1);
    assert(memcmp(view.data, canonical, view.length) == 0);
    window_management_json_destroy(json);
    assert(window_management_window_filter_includes(filter, 7, 12, NULL, 0) == 0);
    assert(window_management_window_filter_includes(filter, 42, 12, NULL, 0) == 1);
    assert(window_management_window_filter_includes(filter, UINT64_MAX, INT64_MIN, NULL, 0) == 1);
    window_management_window_filter_destroy(filter);
}

static void check_filter_identifier_bytes(void) {
    const uint8_t input[] =
        "{\"includedOwnerApplicationIdentifiers\":[\"app.\\u00e9\",\"app\\u0000suffix\"]}";
    const uint8_t composed[] = "app.\xc3\xa9";
    const uint8_t decomposed[] = "app.e\xcc\x81";
    const uint8_t with_nul[] = "app\0suffix";
    WindowManagementJson *json = NULL;
    WindowManagementWindowFilter *filter =
        window_management_window_filter_compile(input, sizeof input - 1, &json);
    assert(filter && window_management_json_view(json).code == 0);
    window_management_json_destroy(json);
    assert(window_management_window_filter_includes(filter, 1, 2, composed,
                                                    sizeof composed - 1) == 1);
    assert(window_management_window_filter_includes(filter, 1, 2, decomposed,
                                                    sizeof decomposed - 1) == 0);
    assert(window_management_window_filter_includes(filter, 1, 2, with_nul,
                                                    sizeof with_nul - 1) == 1);
    assert(window_management_window_filter_includes(filter, 1, 2, with_nul, 3) == 0);
    window_management_window_filter_destroy(filter);
}

static uint32_t record_capture_callback(const void *context) {
    ++*(unsigned *)context;
    return 0;
}

static uint32_t record_capture_owner(const void *context, int32_t pid) {
    (void)pid;
    return record_capture_callback(context);
}

static void check_captured_window_placement(void) {
    unsigned callbacks = 0;
    const WindowManagementMacOSCapturedWindow miss =
        window_management_macos_capture_window(
            NAN, 0, 0, 0.016f, &callbacks, record_capture_callback, record_capture_owner);
    assert(miss.window == NULL && miss.process_identifier == 0);
    assert(callbacks == 0);
    const WindowManagementPlacementRequest placement = {0};
    const WindowManagementRectResult frame = window_management_macos_captured_window_frame(NULL);
    assert(frame.code == 1 && frame.frame.x == 0 && frame.frame.y == 0 &&
           frame.frame.width == 0 && frame.frame.height == 0);
#ifdef __APPLE__
    assert(window_management_macos_place_window(placement, NULL, 0) ==
           WindowManagementMacOSPlacementStatus_InvalidArgument);
#else
    assert(window_management_macos_place_window(placement, NULL, 0) ==
           WindowManagementMacOSPlacementStatus_UnsupportedPlatform);
#endif
}

static void check_focused_window_requests(void) {
    WindowManagementPlacementRequest placement = {0};
    placement.placement.kind = UINT32_MAX;
    WindowManagementMoveRequest movement = {0};
    movement.direction = UINT32_MAX;
#ifdef __APPLE__
    assert(window_management_macos_place_focused_window(placement, 0) ==
           WindowManagementMacOSPlacementStatus_InvalidArgument);
    assert(window_management_macos_move_focused_window(movement, 0) ==
           WindowManagementMacOSPlacementStatus_InvalidArgument);
    assert(window_management_macos_perform_focused_window_command(UINT32_MAX) ==
           WindowManagementMacOSFocusedWindowCommandStatus_InvalidArgument);
#else
    assert(window_management_macos_place_focused_window(placement, 0) ==
           WindowManagementMacOSPlacementStatus_UnsupportedPlatform);
    assert(window_management_macos_move_focused_window(movement, 0) ==
           WindowManagementMacOSPlacementStatus_UnsupportedPlatform);
    assert(window_management_macos_perform_focused_window_command(
               WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_CLOSE) ==
           WindowManagementMacOSFocusedWindowCommandStatus_UnsupportedPlatform);
#endif
}

static void check_value_projection(void) {
    const uint8_t input[] = "{\"kind\":\"point\",\"x\":-0.0,\"y\":5e-324}";
    WindowManagementDecodedValue projected = {0};
    projected.movement_request.direction = 99;
    assert(!window_management_value_project(1, input, sizeof input - 1, &projected));
    assert(projected.placement_request.display.kind == 2);
    assert(signbit(projected.placement_request.display.x));
    assert(projected.placement_request.display.y == nextafter(0, 1));
    assert(projected.movement_request.direction == 0);

    const uint8_t bad[] = "{\"kind\":\"point\",\"x\":1,\"x\":2,\"y\":0}";
    WindowManagementJson *diagnostic =
        window_management_value_project(1, bad, sizeof bad - 1, &projected);
    WindowManagementJson *canonical = window_management_value_json(1, bad, sizeof bad - 1);
    WindowManagementJsonView view = window_management_json_view(diagnostic);
    WindowManagementJsonView expected = window_management_json_view(canonical);
    assert(view.code == 1 && view.data && view.length == expected.length);
    assert(memcmp(view.data, expected.data, view.length) == 0);
    assert(signbit(projected.placement_request.display.x));
    window_management_json_destroy(diagnostic);
    window_management_json_destroy(canonical);

    diagnostic = window_management_value_project(1, input, sizeof input - 1, NULL);
    assert(diagnostic && window_management_json_view(diagnostic).code == 1);
    window_management_json_destroy(diagnostic);
}

static void check_movement_request_codec(void) {
    const uint8_t default_request[] = "{\"direction\":\"next\"}";
    WindowManagementDecodedValue decoded = {0};
    assert(!window_management_value_project(3, default_request, sizeof default_request - 1,
                                            &decoded));
    assert(decoded.movement_request.direction == 0 &&
           decoded.movement_request.preserves_relative_position == 1);

    const WindowManagementMoveRequest previous = {.direction = 1, .preserves_relative_position = 0};
    const uint8_t expected[] = "{\"direction\":\"previous\",\"preservesRelativePosition\":false}";
    WindowManagementJson *encoded = window_management_move_request_json(previous);
    const WindowManagementJsonView view = window_management_json_view(encoded);
    assert(view.code == 0 && view.data && view.length == sizeof expected - 1);
    assert(memcmp(view.data, expected, view.length) == 0);
    assert(!window_management_value_project(3, view.data, view.length, &decoded));
    window_management_json_destroy(encoded);
    assert(decoded.movement_request.direction == 1 &&
           decoded.movement_request.preserves_relative_position == 0);
}

int main(void) {
    check_canonical_filter();
    check_filter_identifier_bytes();
    check_captured_window_placement();
    check_focused_window_requests();
    check_value_projection();
    check_movement_request_codec();
    const WindowManagementMacOSWindowListRequest retired_owner_request = {.selection = 4};
    const WindowManagementMacOSWindowListResult invalid_selection =
        window_management_macos_copy_window_list(
            retired_owner_request, NULL, NULL, 0, NULL, NULL, NULL, NULL);
    const WindowManagementMacOSWindowSelection invalid_default = {.selection = 4};
    const WindowManagementMacOSWindowListResult invalid_default_selection =
        window_management_macos_copy_default_window_list(
            invalid_default, NULL, NULL, 0, NULL, NULL, NULL, NULL);
#ifdef __APPLE__
    assert(invalid_selection.status == WindowManagementMacOSWindowListStatus_InvalidArgument);
    assert(invalid_default_selection.status == WindowManagementMacOSWindowListStatus_InvalidArgument);
    const WindowManagementMacOSWindowListRequest valid_request = {0};
    const WindowManagementMacOSWindowListResult invalid_levels =
        window_management_macos_copy_window_list(
            valid_request, NULL, NULL, 1, NULL, NULL, NULL, NULL);
    assert(invalid_levels.status == WindowManagementMacOSWindowListStatus_InvalidArgument);
    assert(invalid_levels.count == 0 && invalid_levels.snapshots == NULL);
    const WindowManagementMacOSWindowSelection exact_window = {
        .selection = 3, .target_window_identifier = 42,
    };
    const WindowManagementMacOSWindowListResult invalid_default_levels =
        window_management_macos_copy_default_window_list(
            exact_window, NULL, NULL, 1, NULL, NULL, NULL, NULL);
    assert(invalid_default_levels.status == WindowManagementMacOSWindowListStatus_InvalidArgument);
    assert(invalid_default_levels.count == 0 && invalid_default_levels.snapshots == NULL);
#else
    assert(invalid_selection.status == WindowManagementMacOSWindowListStatus_SourceUnavailable);
    assert(invalid_default_selection.status == WindowManagementMacOSWindowListStatus_SourceUnavailable);
#endif
    assert(invalid_selection.count == 0 && invalid_selection.snapshots == NULL);
    assert(invalid_default_selection.count == 0 && invalid_default_selection.snapshots == NULL);
    WindowManagementMacOSWindowSnapshotView view = {.window_identifier = 123};
    assert(window_management_macos_window_snapshot_at(NULL, 0, &view) == 0);
    assert(view.window_identifier == 123);
    window_management_macos_window_snapshots_destroy(NULL);
    const char *filter_json = "{\"includedOwnerApplicationIdentifiers\":[\"\"],"
                              "\"includedWindowIdentifiers\":[18446744073709551615]}";
    WindowManagementJson *filter_json_owner = NULL;
    WindowManagementWindowFilter *filter = window_management_window_filter_compile(
        (const uint8_t *)filter_json, strlen(filter_json), &filter_json_owner);
    assert(filter);
    WindowManagementJsonView filter_view = window_management_json_view(filter_json_owner);
    assert(filter_view.code == 0 && filter_view.data && filter_view.length);
    window_management_json_destroy(filter_json_owner);
    assert(window_management_window_filter_includes(filter, UINT64_MAX, 12, (const uint8_t *)"",
                                                    0) == 1);
    assert(window_management_window_filter_includes(filter, 1, 12, (const uint8_t *)"", 0) == 0);
    assert(window_management_window_filter_includes(filter, UINT64_MAX, 12, NULL, 0) == 0);
    const uint8_t invalid_utf8[] = {0xff};
    assert(window_management_window_filter_includes(filter, UINT64_MAX, 12, invalid_utf8, 1) == 2);
    assert(window_management_window_filter_includes(filter, UINT64_MAX, 12, NULL, 1) == 2);
    window_management_window_filter_destroy(filter);
    filter = window_management_window_filter_compile((const uint8_t *)"{}", 2, &filter_json_owner);
    assert(window_management_window_filter_includes(filter, 1, 12, NULL, 0) == 1);
    window_management_window_filter_destroy(filter);
    assert(window_management_json_view(filter_json_owner).code == 0);
    window_management_json_destroy(filter_json_owner);
    const uint8_t invalid_filter[] = "{\"unknown\":true}";
    filter = window_management_window_filter_compile(invalid_filter, sizeof invalid_filter - 1,
                                                     &filter_json_owner);
    assert(!filter);
    filter_view = window_management_json_view(filter_json_owner);
    assert(filter_view.code == 1 && filter_view.data && filter_view.length);
    assert(window_management_window_filter_includes(filter, 0, 0, NULL, 0) == 2);
    window_management_json_destroy(filter_json_owner);
    window_management_window_filter_destroy(NULL);
    const WindowManagementRect normalized_rect =
        window_management_rect_normalize((WindowManagementRect){60, NAN, -20, INFINITY});
    assert(normalized_rect.x == 40 && normalized_rect.y == 0 && normalized_rect.width == 20 &&
           normalized_rect.height == 0);
    assert(window_management_rect_contains((WindowManagementRect){0, 0, 10, 10}, 0, 0) == 1);
    assert(window_management_rect_contains((WindowManagementRect){0, 0, 10, 10}, 10, 0) == 0);
    assert(window_management_abi_version() == WINDOW_MANAGEMENT_ABI_VERSION);
    assert(sizeof(WindowManagementRect) == 32 && sizeof(WindowManagementDisplay) == 80);
    assert(sizeof(WindowManagementPlacement) == 72);
    assert(sizeof(WindowManagementDisplayTarget) == 40);
    assert(sizeof(WindowManagementPlacementRequest) == 128 &&
           sizeof(WindowManagementPlacementRequestResult) == 136 &&
           sizeof(WindowManagementMoveRequest) == 8);
    assert(sizeof(WindowManagementJsonView) == 24);
    WindowManagementRect area = {0, 0, 100, 80};
    WindowManagementPlacement grid = {
        .kind = 1, .columns = 2, .rows = 1, .column = 1, .row = 0, .column_span = 1, .row_span = 1};
    WindowManagementPlacementRequest raw = {
        .placement = {.kind = 2, .width_ratio = INFINITY, .height_ratio = NAN},
        .display = {.kind = 3, .identifier = UINT64_MAX}, .area = 1, .inset = INFINITY};
    WindowManagementPlacementRequestResult normalized =
        window_management_placement_request_normalize(raw);
    assert(normalized.code == 0 && normalized.value.placement.width_ratio == 1 &&
           normalized.value.placement.height_ratio == 0);
    assert(normalized.value.display.identifier == UINT64_MAX && normalized.value.area == 1 &&
           normalized.value.inset == 0);
    raw.display.kind = 99;
    assert(window_management_placement_request_normalize(raw).code == 1);
    WindowManagementDisplay display = {
        .frame = area, .visible_frame = area, .identifier = 0, .has_identifier = 1, .is_main = 1};
    WindowManagementPlacementRequest request = {
        .placement = grid, .display = {.kind = 3, .identifier = 0}, .area = 0, .inset = 0};
    WindowManagementRectResult frame =
        window_management_placement_resolve(request, area, &display, 1, 0);
    assert(frame.code == 0 && frame.frame.x == 50 && frame.frame.width == 50 &&
           frame.frame.height == 80);
    request.display.identifier = UINT64_MAX;
    assert(window_management_placement_resolve(request, area, &display, 1, 0).code == 2);
    assert(window_management_placement_resolve(request, area, &display, 1, 1).code == 0);
    request.area = 1;
    request.inset = 8;
    WindowManagementJson *encoded = window_management_placement_request_json(request);
    WindowManagementJsonView encoded_view = window_management_json_view(encoded);
    assert(encoded_view.code == 0 && encoded_view.data && encoded_view.length);
    size_t encoded_length = encoded_view.length;
    uint8_t *copy = malloc(encoded_length);
    assert(copy);
    memcpy(copy, encoded_view.data, encoded_length);
    window_management_json_destroy(encoded);
    WindowManagementJson *canonical = window_management_value_json(2, copy, encoded_length);
    WindowManagementJsonView canonical_view = window_management_json_view(canonical);
    assert(canonical_view.code == 0 && canonical_view.length == encoded_length);
    assert(memcmp(canonical_view.data, copy, encoded_length) == 0);
    window_management_json_destroy(canonical);
    WindowManagementDecodedValue decoded;
    assert(!window_management_value_project(2, copy, encoded_length, &decoded));
    assert(decoded.placement_request.placement.column == 1 &&
           decoded.placement_request.display.identifier == UINT64_MAX &&
           decoded.placement_request.area == 1 && decoded.placement_request.inset == 8 &&
           decoded.movement_request.preserves_relative_position == 0);
    free(copy);
    WindowManagementMoveRequest move = {.direction = 0, .preserves_relative_position = 1};
    assert(window_management_movement_plan(move, area, NULL, 0, 1).code == 2);
    assert(window_management_movement_plan(move, area, &display, SIZE_MAX, 1).code == 1);
    assert(sizeof(WindowManagementMovementPlanResult) == 40);
    WindowManagementRect reversed = {60, 60, -20, -20};
    WindowManagementMovementPlanResult plan =
        window_management_movement_plan(move, reversed, &display, 1, 0);
    assert(plan.code == 0 && plan.requires_frame_write == 0 && plan.frame.x == 40 &&
           plan.frame.y == 40 && plan.frame.width == 20 && plan.frame.height == 20);
    WindowManagementDisplay gap_displays[] = {
        {.frame = {100, -100, 300, 300}, .visible_frame = {100, -80, 300, 280}},
        {.frame = {-400, -100, 200, 300}, .visible_frame = {-400, -100, 200, 300}},
    };
    WindowManagementRect spanning = {-250, -50, 450, 100};
    WindowManagementPlacementRequest fill_current = {.placement = {.kind = 0},
                                                     .display = {.kind = 1}};
    frame = window_management_placement_resolve(fill_current, spanning, gap_displays, 2, 0);
    assert(frame.code == 0 && frame.frame.x == 100 && frame.frame.y == -80 &&
           frame.frame.height == 280);
    move.preserves_relative_position = 0;
    plan = window_management_movement_plan(move, spanning, gap_displays, 2, 0);
    assert(plan.code == 0 && plan.requires_frame_write == 1 && plan.frame.x == -400 &&
           plan.frame.y == 0 && plan.frame.width == 200);
    WindowManagementPlacementRequest fill_at_point = fill_current;
    fill_at_point.display = (WindowManagementDisplayTarget){.kind = 2, .x = 100};
    frame = window_management_placement_resolve(fill_at_point, spanning, gap_displays, 2, 0);
    assert(frame.code == 0 && frame.frame.x == 100 && frame.frame.y == -80);
    fill_at_point.display.x = -25;
    assert(window_management_placement_resolve(fill_at_point, spanning, gap_displays, 2, 0).code == 2);
    assert(window_management_placement_resolve(fill_at_point, spanning, NULL, 0, 0).code == 2);
    assert(window_management_placement_resolve(fill_at_point, spanning, NULL, 2, 0).code == 1);
    WindowManagementPlacementRequest missing_display = fill_current;
    missing_display.display = (WindowManagementDisplayTarget){.kind = 3, .identifier = 99};
    assert(window_management_placement_resolve(missing_display, spanning, gap_displays, 2, 0).code == 2);
    frame = window_management_placement_resolve(missing_display, spanning, gap_displays, 2, 1);
    assert(frame.code == 0 && frame.frame.x == -400 && frame.frame.y == -100 &&
           frame.frame.width == 200 && frame.frame.height == 300);
    const WindowManagementDisplay coincident[] = {
        {.frame = {-0.0, -0.0, 100, 100}, .visible_frame = {9, 0, 91, 100},
         .identifier = 9, .has_identifier = 1},
        {.frame = {0, 0, 100, 100}, .visible_frame = {1, 0, 99, 100},
         .identifier = 1, .has_identifier = 1},
    };
    fill_at_point.display = (WindowManagementDisplayTarget){.kind = 2, .x = 10, .y = 10};
    frame = window_management_placement_resolve(fill_at_point, area, coincident, 2, 0);
    assert(frame.code == 0 && frame.frame.x == 1);
    const double smallest = DBL_TRUE_MIN;
    const WindowManagementRect tiny_area = {0, 0, 3 * smallest, 7 * smallest};
    const WindowManagementDisplay tiny_display = {
        .frame = tiny_area, .visible_frame = tiny_area, .is_main = 1};
    WindowManagementPlacementRequest tiny_fill = {.inset = DBL_MAX};
    frame = window_management_placement_resolve(tiny_fill, area, &tiny_display, 1, 0);
    assert(frame.code == 0 && frame.frame.x == 2 * smallest && frame.frame.y == 2 * smallest &&
           frame.frame.width == 0 && frame.frame.height == 4 * smallest);
    tiny_fill.inset = INFINITY;
    frame = window_management_placement_resolve(tiny_fill, area, &tiny_display, 1, 0);
    assert(frame.code == 0 && frame.frame.x == 0 && frame.frame.y == 0 &&
           frame.frame.width == tiny_area.width && frame.frame.height == tiny_area.height);
    const WindowManagementDisplay tiny_grid_display = {
        .frame = {0, 0, 2 * smallest, 2 * smallest},
        .visible_frame = {0, 0, smallest, smallest},
        .is_main = 1,
    };
    const WindowManagementPlacementRequest tiny_grid = {
        .placement = {.kind = 1, .columns = 8, .rows = 8, .column = 4, .row = 4,
                      .column_span = 4, .row_span = 4},
        .area = 1,
    };
    frame = window_management_placement_resolve(tiny_grid, area, &tiny_grid_display, 1, 0);
    assert(frame.code == 0 && frame.frame.x == smallest && frame.frame.y == smallest &&
           frame.frame.width == smallest && frame.frame.height == smallest);
    WindowManagementDisplay precision_displays[] = {
        {.frame = {0, 0, 100, 100}, .visible_frame = {0, 0, 100, 100}},
        {.frame = {200, 0, 100, 100}, .visible_frame = {200, 0, 100, 100}},
    };
    WindowManagementRect tiny = {1, 1, DBL_TRUE_MIN, DBL_TRUE_MIN};
    frame = window_management_placement_resolve(fill_current, tiny, precision_displays, 2, 0);
    assert(frame.code == 0 && frame.frame.x == 0 && frame.frame.width == 100);
    plan = window_management_movement_plan(move, tiny, precision_displays, 2, 0);
    assert(plan.code == 0 && plan.requires_frame_write == 1 && plan.frame.x == 250 &&
           plan.frame.y == 50 && plan.frame.width == tiny.width && plan.frame.height == tiny.height);
    const char *json = "{\"placement\":{\"kind\":\"fill\"}}";
    const char *bad = "{\"placement\":{\"kind\":\"fill\",\"extra\":0}}";
    WindowManagementJson *owner =
        window_management_value_project(2, (const uint8_t *)bad, strlen(bad), &decoded);
    assert(window_management_json_view(owner).code == 1);
    assert(decoded.placement_request.display.identifier == UINT64_MAX);
    window_management_json_destroy(owner);
    owner = window_management_value_json(99, (const uint8_t *)json, strlen(json));
    assert(window_management_json_view(owner).code == 1);
    window_management_json_destroy(owner);
    assert(window_management_json_view(NULL).code == 1);
    window_management_json_destroy(NULL);
    puts("WindowManagement C ABI passed filters, geometry, and native result views.");
    return 0;
}
