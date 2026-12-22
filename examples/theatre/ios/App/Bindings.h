// Written by `cargo run -p theatre --bin bindings` from the Rust declaration. Change that, not this.
#pragma once

#include <stdint.h>

/// The fingerprint of the contract that the library was built from.
uint64_t ferrux_contract_SeatingPlan(void);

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
double ferrux_SeatingPlan_height(uint32_t seats, uint32_t columns);

/// Where `seat` is.
void ferrux_SeatingPlan_place(uint32_t seat, uint32_t columns, SeatingPlanPlace *_Nonnull place);

/// The seat under a finger, or `seats` when there is none there.
uint32_t ferrux_SeatingPlan_touched(double left, double top, uint32_t seats, uint32_t columns);
