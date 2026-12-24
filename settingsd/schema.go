package main

import (
	"fmt"
	"regexp"
	"strings"
)

// Kind is how a setting is typed on D-Bus and in TOML.
type Kind string

const (
	KindEnum   Kind = "enum"   // string from Choices
	KindString Kind = "string" // string matching Pattern
	KindInt    Kind = "int"    // int64 in [Min, Max]
	KindFloat  Kind = "float"  // float64 in [Min, Max]
	KindBool   Kind = "bool"   // true or false
)

// Setting describes one key of compositor.toml that skew-settingsd may change.
// Ranges and choices mirror compositor/src/config.rs, so a value accepted here
// is accepted by the compositor (it re-validates on reload anyway).
type Setting struct {
	Key     string // dotted path: table + "." + name
	Kind    Kind
	Choices []string
	Pattern *regexp.Regexp
	Min     float64
	Max     float64
	Default any
}

// Table and Name split the dotted key at its last dot.
func (s Setting) Table() string { return s.Key[:strings.LastIndex(s.Key, ".")] }
func (s Setting) Name() string  { return s.Key[strings.LastIndex(s.Key, ".")+1:] }

// Values written into TOML strings must not need escaping: the line editor
// writes them verbatim between double quotes.
var (
	command   = regexp.MustCompile(`^[^"\\\n\r#]{1,200}$`)
	xkbLayout = regexp.MustCompile(`^([a-z]{2,8}(,[a-z]{2,8})*)?$`)
	xkbVar    = regexp.MustCompile(`^[a-zA-Z0-9_,-]{0,100}$`)
	xkbOpts   = regexp.MustCompile(`^[a-z0-9_:,]{0,200}$`)
)

var schema = []Setting{
	{Key: "general.mode", Kind: KindEnum, Choices: []string{"classic", "modern", "tiling"}, Default: "classic"},
	{Key: "general.terminal", Kind: KindString, Pattern: command, Default: "foot"},
	{Key: "general.browser", Kind: KindString, Pattern: command, Default: "chromium"},
	{Key: "general.scale", Kind: KindFloat, Min: 0.5, Max: 4.0, Default: 1.0},
	{Key: "keybindings.preset", Kind: KindEnum, Choices: []string{"skew", "omarchy", "hyprland", "windows", "macos"}, Default: "skew"},
	{Key: "input.keyboard.layout", Kind: KindString, Pattern: xkbLayout, Default: ""},
	{Key: "input.keyboard.variant", Kind: KindString, Pattern: xkbVar, Default: ""},
	{Key: "input.keyboard.options", Kind: KindString, Pattern: xkbOpts, Default: ""},
	{Key: "input.keyboard.repeat_rate", Kind: KindInt, Min: 1, Max: 100, Default: int64(25)},
	{Key: "input.keyboard.repeat_delay", Kind: KindInt, Min: 100, Max: 2000, Default: int64(200)},
	{Key: "input.mouse.speed", Kind: KindFloat, Min: -1.0, Max: 1.0, Default: 0.0},
	{Key: "input.mouse.natural_scroll", Kind: KindBool, Default: false},
	{Key: "input.touchpad.speed", Kind: KindFloat, Min: -1.0, Max: 1.0, Default: 0.0},
	{Key: "input.touchpad.natural_scroll", Kind: KindBool, Default: true},
	{Key: "input.touchpad.tap_to_click", Kind: KindBool, Default: true},
	{Key: "input.touchpad.disable_while_typing", Kind: KindBool, Default: true},
	{Key: "layout.outer_gap", Kind: KindInt, Min: 0, Max: 200, Default: int64(8)},
	{Key: "layout.inner_gap", Kind: KindInt, Min: 0, Max: 200, Default: int64(8)},
	{Key: "layout.border_width", Kind: KindInt, Min: 0, Max: 32, Default: int64(2)},
	{Key: "layout.master_ratio", Kind: KindFloat, Min: 0.1, Max: 0.9, Default: 0.55},
}

func lookup(key string) (Setting, bool) {
	for _, s := range schema {
		if s.Key == key {
			return s, true
		}
	}
	return Setting{}, false
}

// Normalize validates v for s and returns it in its canonical Go type
// (string, int64 or float64). D-Bus clients may send any integer width or a
// float for an int setting, so numbers are converted, not type-asserted.
func (s Setting) Normalize(v any) (any, error) {
	switch s.Kind {
	case KindEnum, KindString:
		str, ok := v.(string)
		if !ok {
			return nil, fmt.Errorf("%s: expected a string", s.Key)
		}
		if s.Kind == KindEnum {
			for _, c := range s.Choices {
				if c == str {
					return str, nil
				}
			}
			return nil, fmt.Errorf("%s: %q is not one of %s", s.Key, str, strings.Join(s.Choices, ", "))
		}
		if !s.Pattern.MatchString(str) {
			return nil, fmt.Errorf("%s: %q is not a valid value", s.Key, str)
		}
		return str, nil
	case KindInt, KindFloat:
		f, ok := toFloat(v)
		if !ok {
			return nil, fmt.Errorf("%s: expected a number", s.Key)
		}
		if f < s.Min || f > s.Max {
			return nil, fmt.Errorf("%s: %v is outside %v..%v", s.Key, f, s.Min, s.Max)
		}
		if s.Kind == KindInt {
			if f != float64(int64(f)) {
				return nil, fmt.Errorf("%s: expected a whole number", s.Key)
			}
			return int64(f), nil
		}
		return f, nil
	case KindBool:
		b, ok := v.(bool)
		if !ok {
			return nil, fmt.Errorf("%s: expected true or false", s.Key)
		}
		return b, nil
	}
	return nil, fmt.Errorf("%s: unknown kind", s.Key)
}

func toFloat(v any) (float64, bool) {
	switch n := v.(type) {
	case int:
		return float64(n), true
	case int16:
		return float64(n), true
	case int32:
		return float64(n), true
	case int64:
		return float64(n), true
	case uint16:
		return float64(n), true
	case uint32:
		return float64(n), true
	case uint64:
		return float64(n), true
	case byte:
		return float64(n), true
	case float64:
		return n, true
	}
	return 0, false
}

// Literal renders a normalized value as a TOML literal.
func Literal(v any) string {
	switch x := v.(type) {
	case string:
		return `"` + x + `"`
	case bool:
		return fmt.Sprintf("%t", x)
	case int64:
		return fmt.Sprintf("%d", x)
	case float64:
		s := fmt.Sprintf("%g", x)
		if !strings.ContainsAny(s, ".e") {
			s += ".0" // keep it a TOML float
		}
		return s
	}
	return fmt.Sprint(v)
}
