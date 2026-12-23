package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"

	"github.com/BurntSushi/toml"
)

// Store reads and writes the user's compositor.toml. The compositor polls the
// file and applies changes live, so writing it is the whole job.
type Store struct {
	Path     string // ~/.config/skew/compositor.toml
	SeedPath string // /etc/skew/compositor.toml: copied on first write
}

func defaultStore() (Store, error) {
	dir := os.Getenv("XDG_CONFIG_HOME")
	if dir == "" {
		home := os.Getenv("HOME")
		if home == "" {
			return Store{}, errors.New("no config directory: set HOME")
		}
		dir = filepath.Join(home, ".config")
	}
	return Store{
		Path:     filepath.Join(dir, "skew", "compositor.toml"),
		SeedPath: "/etc/skew/compositor.toml",
	}, nil
}

// text is the user's file, or (before their first change) the system file the
// compositor is actually using, so a first write keeps the admin's defaults.
func (s Store) text() (string, error) {
	for _, p := range []string{s.Path, s.SeedPath} {
		b, err := os.ReadFile(p)
		if err == nil {
			return string(b), nil
		}
		if !errors.Is(err, fs.ErrNotExist) {
			return "", fmt.Errorf("%s: %w", p, err)
		}
	}
	return "", nil
}

func parse(text string) (map[string]any, error) {
	var doc map[string]any
	if _, err := toml.Decode(text, &doc); err != nil {
		return nil, err
	}
	return doc, nil
}

func dig(doc map[string]any, s Setting) (any, bool) {
	cur := any(doc)
	for _, part := range append(splitTable(s.Table()), s.Name()) {
		m, ok := cur.(map[string]any)
		if !ok {
			return nil, false
		}
		if cur, ok = m[part]; !ok {
			return nil, false
		}
	}
	return cur, true
}

func splitTable(t string) []string {
	var out []string
	start := 0
	for i := 0; i < len(t); i++ {
		if t[i] == '.' {
			out = append(out, t[start:i])
			start = i + 1
		}
	}
	return append(out, t[start:])
}

// All returns every schema setting's current value (default when unset or
// invalid in the file: the compositor would fall back the same way).
func (s Store) All() (map[string]any, error) {
	text, err := s.text()
	if err != nil {
		return nil, err
	}
	doc, err := parse(text)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", s.Path, err)
	}
	out := make(map[string]any, len(schema))
	for _, set := range schema {
		out[set.Key] = set.Default
		if v, ok := dig(doc, set); ok {
			if n, err := set.Normalize(v); err == nil {
				out[set.Key] = n
			}
		}
	}
	return out, nil
}

// Set validates and writes one setting, atomically. The edited text is parsed
// again and must read back the new value before it replaces the file, so a
// layout the line editor doesn't understand fails loudly instead of corrupting
// the config.
func (s Store) Set(key string, value any) (any, error) {
	set, ok := lookup(key)
	if !ok {
		return nil, fmt.Errorf("unknown setting %q", key)
	}
	v, err := set.Normalize(value)
	if err != nil {
		return nil, err
	}
	text, err := s.text()
	if err != nil {
		return nil, err
	}
	if _, err := parse(text); err != nil {
		return nil, fmt.Errorf("%s has a syntax error, fix it first: %w", s.Path, err)
	}
	edited := SetValue(text, set.Table(), set.Name(), Literal(v))
	doc, err := parse(edited)
	if err != nil {
		return nil, fmt.Errorf("could not edit %s safely (%v); change %s by hand", s.Path, err, key)
	}
	if got, ok := dig(doc, set); !ok {
		return nil, fmt.Errorf("could not edit %s safely; change %s by hand", s.Path, key)
	} else if n, err := set.Normalize(got); err != nil || n != v {
		return nil, fmt.Errorf("could not edit %s safely; change %s by hand", s.Path, key)
	}
	if err := os.MkdirAll(filepath.Dir(s.Path), 0o755); err != nil {
		return nil, err
	}
	tmp := s.Path + ".tmp"
	if err := os.WriteFile(tmp, []byte(edited), 0o644); err != nil {
		return nil, err
	}
	return v, os.Rename(tmp, s.Path)
}

func (s Store) stamp() string {
	fi, err := os.Stat(s.Path)
	if err != nil {
		return ""
	}
	return fi.ModTime().String() + fmt.Sprint(fi.Size())
}
