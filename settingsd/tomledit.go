package main

import (
	"fmt"
	"strings"
)

// SetValue returns text with table.name set to literal, changing only that one
// line (or adding one), so comments, ordering and the user's formatting
// survive (D-007: the file is theirs; the GUI is just another editor).
//
// It understands the subset of TOML that compositor.toml uses: [table]
// headers and `name = value  # comment` lines. Anything cleverer (dotted keys,
// inline tables) is caught by the caller, which re-parses the result and
// refuses the write if the value did not land where expected.
func SetValue(text, table, name, literal string) string {
	lines := strings.Split(text, "\n")
	current := ""
	tableFound := false
	lastInTable := -1 // last non-blank, non-comment line of the target table
	headerAt := -1
	for i, line := range lines {
		trimmed := strings.TrimSpace(line)
		if strings.HasPrefix(trimmed, "[") && !strings.HasPrefix(trimmed, "[[") {
			end := strings.Index(trimmed, "]")
			if end > 0 {
				current = strings.TrimSpace(trimmed[1:end])
				if current == table {
					tableFound, headerAt, lastInTable = true, i, i
				}
				continue
			}
		}
		if current != table || trimmed == "" || strings.HasPrefix(trimmed, "#") {
			continue
		}
		lastInTable = i
		key, _, ok := strings.Cut(trimmed, "=")
		if !ok || strings.TrimSpace(key) != name {
			continue
		}
		indent := line[:len(line)-len(strings.TrimLeft(line, " \t"))]
		lines[i] = indent + name + " = " + literal + trailingComment(line)
		return strings.Join(lines, "\n")
	}
	entry := name + " = " + literal
	if tableFound {
		at := lastInTable + 1
		if at <= headerAt {
			at = headerAt + 1
		}
		lines = append(lines[:at], append([]string{entry}, lines[at:]...)...)
		return strings.Join(lines, "\n")
	}
	out := strings.TrimRight(text, "\n")
	if out != "" {
		out += "\n\n"
	}
	return out + fmt.Sprintf("[%s]\n%s\n", table, entry)
}

// trailingComment returns the `  # ...` part of a key line, if any, keeping its
// spacing. A '#' inside a quoted string is not a comment.
func trailingComment(line string) string {
	inString := false
	for i, r := range line {
		switch {
		case r == '"' && (i == 0 || line[i-1] != '\\'):
			inString = !inString
		case r == '#' && !inString:
			j := i
			for j > 0 && (line[j-1] == ' ' || line[j-1] == '\t') {
				j--
			}
			return line[j:]
		}
	}
	return ""
}
