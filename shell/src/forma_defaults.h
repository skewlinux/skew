#pragma once

// Single-source-of-truth defaults synced with the Rust `forma` crate.
// Verified by `cargo test -p forma --test shell_defaults_sync`.

namespace skew::forma_defaults {

struct RoleEntry {
    const char* role;
    const char* hex;
};

struct ShadowSpec {
    double offsetY;
    double blur;
    double opacity;
};

struct SpringSpec {
    double dampingRatio;
    double response;
};

constexpr double CORNER_NONE_BASE = 0.0;
constexpr double CORNER_XS_BASE = 4.0;
constexpr double CORNER_SM_BASE = 8.0;
constexpr double CORNER_MD_BASE = 12.0;
constexpr double CORNER_LG_BASE = 16.0;
constexpr double CORNER_XL_BASE = 24.0;

constexpr int SPACE_GRID = 4;

constexpr ShadowSpec ELEVATIONS[6] = {
    {0.0, 0.0, 0.0},
    {1.0, 3.0, 0.30},
    {2.0, 6.0, 0.32},
    {4.0, 10.0, 0.34},
    {6.0, 14.0, 0.36},
    {8.0, 18.0, 0.38},
};

constexpr SpringSpec SPRING_SNAPPY = {0.90, 0.25};
constexpr SpringSpec SPRING_EXPRESSIVE = {0.75, 0.30};
constexpr SpringSpec SPRING_GENTLE = {1.00, 0.40};

constexpr RoleEntry DARK_ROLES[] = {
    {"surface", "#0E0E10"},
    {"surface-dim", "#0E0E10"},
    {"surface-bright", "#2C2B2E"},
    {"surface-container-lowest", "#09090B"},
    {"surface-container-low", "#151517"},
    {"surface-container", "#19191C"},
    {"surface-container-high", "#232326"},
    {"surface-container-highest", "#2E2D31"},
    {"on-surface", "#FFF4DF"},
    {"on-surface-variant", "#CFC6B8"},
    {"primary", "#FFB547"},
    {"on-primary", "#2E1A00"},
    {"primary-container", "#633F00"},
    {"on-primary-container", "#FFDDB4"},
    {"secondary", "#DEC2A1"},
    {"on-secondary", "#3E2D16"},
    {"secondary-container", "#56432B"},
    {"on-secondary-container", "#FBDEBC"},
    {"tertiary", "#B9CDA0"},
    {"on-tertiary", "#253515"},
    {"tertiary-container", "#3B4C29"},
    {"on-tertiary-container", "#D5EABB"},
    {"error", "#FFB4AB"},
    {"on-error", "#690005"},
    {"error-container", "#93000A"},
    {"on-error-container", "#FFDAD6"},
    {"outline", "#8F887C"},
    {"outline-variant", "#45423D"},
    {"inverse-surface", "#EDE0D4"},
    {"inverse-on-surface", "#362F27"},
    {"scrim", "#000000"},
    {"shadow", "#000000"},
};

constexpr RoleEntry LIGHT_ROLES[] = {
    {"surface", "#FFF8F4"},
    {"surface-dim", "#E5D8CC"},
    {"surface-bright", "#FFF8F4"},
    {"surface-container-lowest", "#FFFFFF"},
    {"surface-container-low", "#FFF1E5"},
    {"surface-container", "#F9ECDF"},
    {"surface-container-high", "#F3E6DA"},
    {"surface-container-highest", "#EDE0D4"},
    {"on-surface", "#211B13"},
    {"on-surface-variant", "#4F4539"},
    {"primary", "#805611"},
    {"on-primary", "#FFFFFF"},
    {"primary-container", "#FFDDB4"},
    {"on-primary-container", "#633F00"},
    {"secondary", "#705B40"},
    {"on-secondary", "#FFFFFF"},
    {"secondary-container", "#FBDEBC"},
    {"on-secondary-container", "#56432B"},
    {"tertiary", "#52643F"},
    {"on-tertiary", "#FFFFFF"},
    {"tertiary-container", "#D5EABB"},
    {"on-tertiary-container", "#3B4C29"},
    {"error", "#BA1A1A"},
    {"on-error", "#FFFFFF"},
    {"error-container", "#FFDAD6"},
    {"on-error-container", "#93000A"},
    {"outline", "#817567"},
    {"outline-variant", "#D3C4B4"},
    {"inverse-surface", "#362F27"},
    {"inverse-on-surface", "#FCEFE2"},
    {"scrim", "#000000"},
    {"shadow", "#000000"},
};

} // namespace skew::forma_defaults
