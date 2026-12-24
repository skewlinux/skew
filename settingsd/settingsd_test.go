package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

const sample = `# Skew compositor config
[general]
terminal = "foot"   # used by Super+Enter
mode = "classic"

[layout]
outer_gap = 8       # 0..=200
`

func TestSetValueChangesOnlyTheLine(t *testing.T) {
	out := SetValue(sample, "general", "mode", `"tiling"`)
	want := strings.Replace(sample, `mode = "classic"`, `mode = "tiling"`, 1)
	if out != want {
		t.Fatalf("got:\n%s\nwant:\n%s", out, want)
	}
	// Trailing comments and their spacing survive.
	out = SetValue(sample, "layout", "outer_gap", "12")
	if !strings.Contains(out, "outer_gap = 12       # 0..=200") {
		t.Fatalf("comment lost:\n%s", out)
	}
}

func TestSetValueAddsKeysAndTables(t *testing.T) {
	out := SetValue(sample, "general", "browser", `"firefox"`)
	if !strings.Contains(out, "mode = \"classic\"\nbrowser = \"firefox\"\n\n[layout]") {
		t.Fatalf("key not added at the end of its table:\n%s", out)
	}
	out = SetValue(sample, "input.keyboard", "layout", `"us,de"`)
	if !strings.HasSuffix(out, "[input.keyboard]\nlayout = \"us,de\"\n") {
		t.Fatalf("table not appended:\n%s", out)
	}
	if got := SetValue("", "general", "mode", `"modern"`); got != "[general]\nmode = \"modern\"\n" {
		t.Fatalf("empty file: %q", got)
	}
}

func TestTrailingCommentIgnoresHashInStrings(t *testing.T) {
	if c := trailingComment(`terminal = "foot -T #1"  # hi`); c != "  # hi" {
		t.Fatalf("got %q", c)
	}
}

func TestNormalizeValidates(t *testing.T) {
	cases := []struct {
		key  string
		in   any
		want any
		ok   bool
	}{
		{"general.mode", "tiling", "tiling", true},
		{"general.mode", "fancy", nil, false},
		{"layout.outer_gap", int32(12), int64(12), true},
		{"layout.outer_gap", 12.0, int64(12), true},
		{"layout.outer_gap", 12.5, nil, false},
		{"layout.outer_gap", int64(500), nil, false},
		{"general.scale", int64(2), 2.0, true},
		{"input.keyboard.layout", "us,de", "us,de", true},
		{"input.keyboard.layout", "us; rm -rf", nil, false},
		{"general.terminal", "foot \"x\"", nil, false},
	}
	for _, c := range cases {
		set, _ := lookup(c.key)
		got, err := set.Normalize(c.in)
		if (err == nil) != c.ok || (c.ok && got != c.want) {
			t.Errorf("%s %v: got %v, %v", c.key, c.in, got, err)
		}
	}
}

func TestStoreSeedsFromSystemFileAndRefusesUnsafeEdits(t *testing.T) {
	dir := t.TempDir()
	s := Store{Path: filepath.Join(dir, "user", "compositor.toml"), SeedPath: filepath.Join(dir, "etc.toml")}
	if err := os.WriteFile(s.SeedPath, []byte(sample), 0o644); err != nil {
		t.Fatal(err)
	}
	all, err := s.All()
	if err != nil || all["general.mode"] != "classic" || all["keybindings.preset"] != "skew" {
		t.Fatalf("All: %v %v", all, err)
	}
	if _, err := s.Set("general.mode", "modern"); err != nil {
		t.Fatal(err)
	}
	b, _ := os.ReadFile(s.Path)
	if !strings.Contains(string(b), "# Skew compositor config") || !strings.Contains(string(b), `mode = "modern"`) {
		t.Fatalf("user file:\n%s", b)
	}
	// A dotted key the line editor can't see would end up duplicated: the
	// read-back check must refuse instead of corrupting the file.
	tricky := "[input]\nkeyboard.layout = \"us\"\n"
	if err := os.WriteFile(s.Path, []byte(tricky), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := s.Set("input.keyboard.layout", "de"); err == nil {
		t.Fatal("unsafe edit was accepted")
	}
	if b, _ := os.ReadFile(s.Path); string(b) != tricky {
		t.Fatalf("file changed after a refused edit:\n%s", b)
	}
}

func TestBoolSettingsRoundTrip(t *testing.T) {
	dir := t.TempDir()
	s := Store{Path: filepath.Join(dir, "compositor.toml"), SeedPath: filepath.Join(dir, "none.toml")}
	all, err := s.All()
	if err != nil || all["input.touchpad.tap_to_click"] != true || all["input.mouse.natural_scroll"] != false {
		t.Fatalf("defaults: %v %v", all, err)
	}
	if _, err := s.Set("input.touchpad.tap_to_click", false); err != nil {
		t.Fatal(err)
	}
	if _, err := s.Set("input.mouse.speed", -0.5); err != nil {
		t.Fatal(err)
	}
	b, _ := os.ReadFile(s.Path)
	if !strings.Contains(string(b), "[input.touchpad]\ntap_to_click = false") || !strings.Contains(string(b), "speed = -0.5") {
		t.Fatalf("file:\n%s", b)
	}
	all, _ = s.All()
	if all["input.touchpad.tap_to_click"] != false || all["input.mouse.speed"] != -0.5 {
		t.Fatalf("read back: %v", all)
	}
	if _, err := s.Set("input.touchpad.tap_to_click", "yes"); err == nil {
		t.Fatal("a string was accepted for a bool")
	}
}
