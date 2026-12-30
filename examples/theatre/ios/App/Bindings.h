// Written by `cargo run -p theatre --bin bindings` from the Rust declaration. Change that, not this.
#pragma once

#include <stdint.h>

/// The fingerprint of the contract that the library was built from.
uint64_t oxispan_contract_SeatingPlan(void);

/// A square with a seat in it. The unit is the width of the plan.
typedef struct {
    /// From the left.
    double left;
    /// From the stage.
    double top;
    /// Of the square.
    double side;
} SeatingPlanPlace;

/// How high a plan of `seats` seats is, when it is 1 wide.
double oxispan_SeatingPlan_height(uint32_t seats, uint32_t columns);

/// Where `seat` is.
void oxispan_SeatingPlan_place(uint32_t seat, uint32_t columns, SeatingPlanPlace *_Nonnull place);

/// The seat under a finger, or `seats` when there is none there.
uint32_t oxispan_SeatingPlan_touched(double left, double top, uint32_t seats, uint32_t columns);

/// The fingerprint of the contract that the library was built from.
uint64_t oxispan_contract_Chart(void);

/// The part of the chart between two places.
typedef struct {
    /// Where it starts.
    double low;
    /// Where it ends.
    double high;
} ChartSpan;

/// The span that shows all of `xs`. It is never empty, even when they are.
void oxispan_Chart_whole(const double *_Nonnull xs, uint32_t xs_count, ChartSpan *_Nonnull place);

/// The span to show after a gesture, starting from `low` to `high`.
///
/// The fingers are at `at`, from 0 to 1 across. They have moved by `shift`, in widths
/// of the chart, and spread by `zoom`, where 2 shows half as much. It never leaves the
/// data, nor shows less than the average distance between two points.
void oxispan_Chart_visible(const double *_Nonnull xs, uint32_t xs_count, double low, double high, double at, double shift, double zoom, ChartSpan *_Nonnull place);

/// Where `value` is between `low` and `high`, from 0 to 1.
double oxispan_Chart_place(double value, double low, double high);

/// What is at `place`, from 0 to 1, between `low` and `high`.
double oxispan_Chart_value(double place, double low, double high);

/// Writes the round numbers from `low` to `high`, as many as fit in `round`, and gives
/// back how many they are.
uint32_t oxispan_Chart_ticks(double low, double high, double *_Nonnull round, uint32_t round_count);

/// As `ticks`, for days: whole days, Mondays, or the first of a month or of a year.
uint32_t oxispan_Chart_dates(double low, double high, double *_Nonnull round, uint32_t round_count);

/// Writes the line between `low` and `high` and gives back how many points it has.
///
/// Each point is two numbers, across and up, both from 0 to 1. `points` has room for
/// eight numbers for each pixel across, and four more: when the data has more points
/// than that, the line keeps what a pixel can show, highest and lowest included.
uint32_t oxispan_Chart_trace(const double *_Nonnull xs, uint32_t xs_count, const double *_Nonnull ys, uint32_t ys_count, double low, double high, double bottom, double top, double *_Nonnull points, uint32_t points_count);

/// Which of `xs` is closest to `x`; 0 when there are none.
uint32_t oxispan_Chart_nearest(const double *_Nonnull xs, uint32_t xs_count, double x);
