// skew-settingsd serves org.skewlinux.Settings1 on the session bus: typed,
// validated access to the desktop settings in ~/.config/skew/compositor.toml
// (desktop mode, keyboard, shortcuts preset, gaps). Theme settings belong to
// skew-themed (org.skewlinux.Theme1, D-018).
//
// The file stays the source of truth (D-007): every call re-reads it, writes
// change one line in place, and the file is polled so edits made by hand are
// announced too. Started by D-Bus activation; exits with its bus.
//
//	skew-settingsd            serve on the session bus
//	skew-settingsd get <key>  print one value (no bus needed)
//	skew-settingsd set <key> <value>
//	skew-settingsd list       print every setting and its value
package main

import (
	"fmt"
	"os"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/godbus/dbus/v5"
	"github.com/godbus/dbus/v5/introspect"
)

const (
	busName    = "org.skewlinux.Settings1"
	objectPath = dbus.ObjectPath("/org/skewlinux/Settings1")
	iface      = "org.skewlinux.Settings1"
)

const introspectXML = `<node>
  <interface name="org.skewlinux.Settings1">
    <method name="GetAll"><arg name="values" type="a{sv}" direction="out"/></method>
    <method name="Get">
      <arg name="key" type="s" direction="in"/><arg name="value" type="v" direction="out"/>
    </method>
    <method name="Set">
      <arg name="key" type="s" direction="in"/><arg name="value" type="v" direction="in"/>
    </method>
    <method name="Schema">
      <arg name="settings" type="a(sssdd)" direction="out"/>
    </method>
    <signal name="Changed"><arg name="values" type="a{sv}"/></signal>
  </interface>` + introspect.IntrospectDeclarationString + `</node>`

type service struct {
	store Store
	conn  *dbus.Conn
}

func invalidArgs(err error) *dbus.Error {
	return dbus.NewError("org.freedesktop.DBus.Error.InvalidArgs", []any{err.Error()})
}

func failed(err error) *dbus.Error {
	return dbus.NewError("org.freedesktop.DBus.Error.Failed", []any{err.Error()})
}

func variants(values map[string]any) map[string]dbus.Variant {
	out := make(map[string]dbus.Variant, len(values))
	for k, v := range values {
		out[k] = dbus.MakeVariant(v)
	}
	return out
}

func (s *service) GetAll() (map[string]dbus.Variant, *dbus.Error) {
	values, err := s.store.All()
	if err != nil {
		return nil, failed(err)
	}
	return variants(values), nil
}

func (s *service) Get(key string) (dbus.Variant, *dbus.Error) {
	if _, ok := lookup(key); !ok {
		return dbus.Variant{}, invalidArgs(fmt.Errorf("unknown setting %q", key))
	}
	values, err := s.store.All()
	if err != nil {
		return dbus.Variant{}, failed(err)
	}
	return dbus.MakeVariant(values[key]), nil
}

func (s *service) Set(key string, value dbus.Variant) *dbus.Error {
	if _, err := s.store.Set(key, value.Value()); err != nil {
		return invalidArgs(err)
	}
	s.announce()
	return nil
}

// Schema lists (key, kind, comma-separated choices, min, max).
func (s *service) Schema() ([]struct {
	Key, Kind, Choices string
	Min, Max           float64
}, *dbus.Error) {
	out := make([]struct {
		Key, Kind, Choices string
		Min, Max           float64
	}, 0, len(schema))
	for _, set := range schema {
		out = append(out, struct {
			Key, Kind, Choices string
			Min, Max           float64
		}{set.Key, string(set.Kind), strings.Join(set.Choices, ","), set.Min, set.Max})
	}
	return out, nil
}

func (s *service) announce() {
	values, err := s.store.All()
	if err != nil {
		fmt.Fprintln(os.Stderr, "skew-settingsd:", err)
		return
	}
	if err := s.conn.Emit(objectPath, iface+".Changed", variants(values)); err != nil {
		fmt.Fprintln(os.Stderr, "skew-settingsd: emit:", err)
	}
}

func serve(store Store) error {
	conn, err := dbus.ConnectSessionBus()
	if err != nil {
		return fmt.Errorf("no session bus: %w", err)
	}
	defer conn.Close()
	svc := &service{store: store, conn: conn}
	if err := conn.Export(svc, objectPath, iface); err != nil {
		return err
	}
	if err := conn.Export(introspect.Introspectable(introspectXML), objectPath, "org.freedesktop.DBus.Introspectable"); err != nil {
		return err
	}
	reply, err := conn.RequestName(busName, dbus.NameFlagDoNotQueue)
	if err != nil {
		return err
	}
	if reply != dbus.RequestNameReplyPrimaryOwner {
		return fmt.Errorf("%s is already owned", busName)
	}
	fmt.Fprintf(os.Stderr, "skew-settingsd: serving %s for %s\n", busName, store.Path)
	// Poll like the compositor does: a stat a second is free, and it catches
	// edits from editors, the CLI and the compositor's own tools alike.
	last := store.stamp()
	tick := time.NewTicker(time.Second)
	defer tick.Stop()
	for {
		select {
		case <-conn.Context().Done():
			return nil // bus gone: the session ended
		case <-tick.C:
			if now := store.stamp(); now != last {
				last = now
				svc.announce()
			}
		}
	}
}

// parseCLIValue reads a command-line value as the setting's type.
func parseCLIValue(set Setting, raw string) (any, error) {
	switch set.Kind {
	case KindInt, KindFloat:
		f, err := strconv.ParseFloat(raw, 64)
		if err != nil {
			return nil, fmt.Errorf("%s: expected a number", set.Key)
		}
		return f, nil
	case KindBool:
		b, err := strconv.ParseBool(raw)
		if err != nil {
			return nil, fmt.Errorf("%s: expected true or false", set.Key)
		}
		return b, nil
	}
	return raw, nil
}

func run(args []string) error {
	store, err := defaultStore()
	if err != nil {
		return err
	}
	switch {
	case len(args) == 0:
		return serve(store)
	case args[0] == "list" && len(args) == 1:
		values, err := store.All()
		if err != nil {
			return err
		}
		keys := make([]string, 0, len(values))
		for k := range values {
			keys = append(keys, k)
		}
		sort.Strings(keys)
		for _, k := range keys {
			fmt.Printf("%s = %s\n", k, Literal(values[k]))
		}
		return nil
	case args[0] == "get" && len(args) == 2:
		if _, ok := lookup(args[1]); !ok {
			return fmt.Errorf("unknown setting %q", args[1])
		}
		values, err := store.All()
		if err != nil {
			return err
		}
		fmt.Println(Literal(values[args[1]]))
		return nil
	case args[0] == "set" && len(args) == 3:
		set, ok := lookup(args[1])
		if !ok {
			return fmt.Errorf("unknown setting %q", args[1])
		}
		v, err := parseCLIValue(set, args[2])
		if err != nil {
			return err
		}
		_, err = store.Set(args[1], v)
		return err
	}
	return fmt.Errorf("usage: skew-settingsd [list | get <key> | set <key> <value>]")
}

func main() {
	if err := run(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, "skew-settingsd:", err)
		os.Exit(1)
	}
}
