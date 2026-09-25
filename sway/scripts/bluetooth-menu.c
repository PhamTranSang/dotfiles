#include <gio/gio.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <unistd.h>

#define BLUEZ "org.bluez"
#define ADAPTER "org.bluez.Adapter1"
#define DEVICE "org.bluez.Device1"
#define BATTERY "org.bluez.Battery1"
#define PROPERTIES "org.freedesktop.DBus.Properties"
#define AGENT "org.bluez.Agent1"
#define AGENT_PATH "/org/waybar/BluetoothAgent"
#define SCAN_SECONDS 8

typedef struct {
    char *path;
    char *address;
    char *name;
    char *row;
    gboolean paired;
    gboolean connected;
    int battery;
} DeviceInfo;

typedef struct {
    char *adapter;
    gboolean powered;
    GPtrArray *devices;
} Snapshot;

typedef struct {
    GDBusConnection *bus;
    const char *path;
    const char *label;
    GMainLoop *loop;
    GError *pair_error;
    char *shown_code;
    GSubprocess *display;
} PairContext;

static void device_free(gpointer data) {
    DeviceInfo *device = data;
    g_free(device->path);
    g_free(device->address);
    g_free(device->name);
    g_free(device->row);
    g_free(device);
}

static void snapshot_free(Snapshot *snapshot) {
    if (!snapshot) return;
    g_free(snapshot->adapter);
    g_ptr_array_unref(snapshot->devices);
    g_free(snapshot);
}

static GVariant *call_bluez(GDBusConnection *bus, const char *path,
                            const char *interface, const char *method,
                            GVariant *arguments, int timeout, GError **error) {
    return g_dbus_connection_call_sync(bus, BLUEZ, path, interface, method,
                                       arguments, NULL, G_DBUS_CALL_FLAGS_NONE,
                                       timeout, NULL, error);
}

static gboolean bluez_is_running(GDBusConnection *bus) {
    GVariant *reply = g_dbus_connection_call_sync(bus,
        "org.freedesktop.DBus", "/org/freedesktop/DBus",
        "org.freedesktop.DBus", "NameHasOwner",
        g_variant_new("(s)", BLUEZ), G_VARIANT_TYPE("(b)"),
        G_DBUS_CALL_FLAGS_NO_AUTO_START, 5000, NULL, NULL);
    if (!reply) return FALSE;

    gboolean running = FALSE;
    g_variant_get(reply, "(b)", &running);
    g_variant_unref(reply);
    return running;
}

static char *string_property(GVariant *properties, const char *key) {
    GVariant *value = g_variant_lookup_value(properties, key, G_VARIANT_TYPE_STRING);
    if (!value) return NULL;
    char *text = g_variant_dup_string(value, NULL);
    g_variant_unref(value);
    return text;
}

static gboolean bool_property(GVariant *properties, const char *key) {
    GVariant *value = g_variant_lookup_value(properties, key, G_VARIANT_TYPE_BOOLEAN);
    if (!value) return FALSE;
    gboolean result = g_variant_get_boolean(value);
    g_variant_unref(value);
    return result;
}

static int hid_battery(const char *address) {
    if (!address || strlen(address) != 17) return -1;
    for (const char *p = address; *p; p++) {
        if (!g_ascii_isxdigit(*p) && *p != ':') return -1;
    }

    char *base = g_strdup_printf("/sys/class/power_supply/hid-%s-battery", address);
    char *online_path = g_build_filename(base, "online", NULL);
    char *capacity_path = g_build_filename(base, "capacity", NULL);
    char *online = NULL, *capacity = NULL;
    int result = -1;

    if (g_file_get_contents(online_path, &online, NULL, NULL) &&
        g_file_get_contents(capacity_path, &capacity, NULL, NULL) &&
        g_ascii_strtoll(online, NULL, 10) == 1) {
        char *end = NULL;
        gint64 value = g_ascii_strtoll(capacity, &end, 10);
        if (end != capacity && (*end == '\n' || *end == '\0') &&
            value >= 0 && value <= 100) {
            result = (int)value;
        }
    }
    g_free(online);
    g_free(capacity);
    g_free(online_path);
    g_free(capacity_path);
    g_free(base);
    return result;
}

static int device_battery(GVariant *interfaces, const char *address) {
    GVariant *properties = g_variant_lookup_value(interfaces, BATTERY,
                                                  G_VARIANT_TYPE("a{sv}"));
    if (properties) {
        GVariant *value = g_variant_lookup_value(properties, "Percentage",
                                                 G_VARIANT_TYPE_BYTE);
        if (value) {
            int percentage = g_variant_get_byte(value);
            g_variant_unref(value);
            g_variant_unref(properties);
            return percentage;
        }
        g_variant_unref(properties);
    }
    return hid_battery(address);
}

static int device_compare(gconstpointer left, gconstpointer right) {
    const DeviceInfo *a = *(DeviceInfo *const *)left;
    const DeviceInfo *b = *(DeviceInfo *const *)right;
    return g_ascii_strcasecmp(a->name, b->name);
}

static Snapshot *read_snapshot(GDBusConnection *bus, GError **error) {
    GVariant *reply = call_bluez(bus, "/", "org.freedesktop.DBus.ObjectManager",
                                 "GetManagedObjects", NULL, 5000, error);
    if (!reply) return NULL;

    Snapshot *snapshot = g_new0(Snapshot, 1);
    snapshot->devices = g_ptr_array_new_with_free_func(device_free);
    GVariant *objects = NULL;
    g_variant_get(reply, "(@a{oa{sa{sv}}})", &objects);
    GVariantIter iter;
    g_variant_iter_init(&iter, objects);
    const char *path = NULL;
    GVariant *interfaces = NULL;

    while (g_variant_iter_next(&iter, "{&o@a{sa{sv}}}", &path, &interfaces)) {
        GVariant *adapter = g_variant_lookup_value(interfaces, ADAPTER,
                                                    G_VARIANT_TYPE("a{sv}"));
        if (adapter) {
            if (!snapshot->adapter || g_str_has_suffix(path, "/hci0")) {
                g_free(snapshot->adapter);
                snapshot->adapter = g_strdup(path);
                snapshot->powered = bool_property(adapter, "Powered");
            }
            g_variant_unref(adapter);
        }

        GVariant *properties = g_variant_lookup_value(interfaces, DEVICE,
                                                       G_VARIANT_TYPE("a{sv}"));
        if (properties) {
            DeviceInfo *device = g_new0(DeviceInfo, 1);
            device->path = g_strdup(path);
            device->address = string_property(properties, "Address");
            device->name = string_property(properties, "Alias");
            if (!device->name || !*device->name) {
                g_free(device->name);
                device->name = string_property(properties, "Name");
            }
            if (!device->name || !*device->name) {
                g_free(device->name);
                device->name = g_strdup(device->address ? device->address : "Unknown device");
            }
            device->paired = bool_property(properties, "Paired");
            device->connected = bool_property(properties, "Connected");
            device->battery = device->connected ? device_battery(interfaces, device->address) : -1;
            g_ptr_array_add(snapshot->devices, device);
            g_variant_unref(properties);
        }
        g_variant_unref(interfaces);
    }
    g_variant_unref(objects);
    g_variant_unref(reply);

    g_ptr_array_sort(snapshot->devices, device_compare);
    for (guint i = 0; i < snapshot->devices->len; i++) {
        DeviceInfo *device = g_ptr_array_index(snapshot->devices, i);
        char *clean = g_strdelimit(g_strdup(device->name), "\r\n\t", ' ');
        device->row = device->battery >= 0
            ? g_strdup_printf("%s — %s — %d%%", clean,
                              device->connected ? "Connected" : "Disconnected",
                              device->battery)
            : g_strdup_printf("%s — %s", clean,
                              device->connected ? "Connected" : "Disconnected");
        g_free(clean);

        guint duplicate = 1;
        for (guint j = 0; j < i; j++) {
            DeviceInfo *previous = g_ptr_array_index(snapshot->devices, j);
            if (g_str_has_prefix(previous->row, device->row)) duplicate++;
        }
        if (duplicate > 1) {
            char *unique = g_strdup_printf("%s #%u", device->row, duplicate);
            g_free(device->row);
            device->row = unique;
        }
    }
    return snapshot;
}

static char *json_escape(const char *text) {
    GString *escaped = g_string_new("");
    for (const unsigned char *p = (const unsigned char *)text; *p; p++) {
        switch (*p) {
            case '"': g_string_append(escaped, "\\\""); break;
            case '\\': g_string_append(escaped, "\\\\"); break;
            case '\n': g_string_append(escaped, "\\n"); break;
            case '\r': g_string_append(escaped, "\\r"); break;
            case '\t': g_string_append(escaped, "\\t"); break;
            default:
                if (*p < 0x20) g_string_append_printf(escaped, "\\u%04x", *p);
                else g_string_append_c(escaped, *p);
        }
    }
    return g_string_free(escaped, FALSE);
}

static void print_waybar(Snapshot *snapshot) {
    const char *icon = "";
    const char *css_class = "no-controller";
    GString *tooltip = g_string_new("No Bluetooth adapter");
    if (snapshot->adapter) {
        g_string_assign(tooltip, snapshot->powered ? "Bluetooth: On" : "Bluetooth: Off");
        css_class = snapshot->powered ? "disconnected" : "off";
        icon = snapshot->powered ? "" : "󰂲";
        if (snapshot->powered) {
            gboolean connected = FALSE;
            gboolean any = FALSE;
            for (guint i = 0; i < snapshot->devices->len; i++) {
                DeviceInfo *device = g_ptr_array_index(snapshot->devices, i);
                if (!g_str_has_prefix(device->path, snapshot->adapter) || !device->paired) continue;
                char *safe = g_markup_escape_text(device->row, -1);
                g_string_append_printf(tooltip, "\n%s", safe);
                g_free(safe);
                any = TRUE;
                if (device->connected) connected = TRUE;
            }
            if (!any) g_string_append(tooltip, "\nNo paired devices");
            if (connected) css_class = "connected";
        }
    }
    char *json_tooltip = json_escape(tooltip->str);
    printf("{\"text\":\"%s\",\"tooltip\":\"%s\",\"class\":\"%s\"}\n",
           icon, json_tooltip, css_class);
    g_free(json_tooltip);
    g_string_free(tooltip, TRUE);
}

static char *wofi_menu(const char *prompt, const char *rows, gboolean custom) {
    const char *args[] = {
        "wofi", "--dmenu", "--prompt", prompt, "--width", "500",
        "--lines", "8", custom ? NULL : "--no-custom-entry", NULL
    };
    GError *error = NULL;
    GSubprocess *process = g_subprocess_newv(args,
        G_SUBPROCESS_FLAGS_STDIN_PIPE | G_SUBPROCESS_FLAGS_STDOUT_PIPE |
        G_SUBPROCESS_FLAGS_STDERR_SILENCE, &error);
    if (!process) {
        g_printerr("Cannot open Wofi: %s\n", error->message);
        g_clear_error(&error);
        return NULL;
    }
    char *output = NULL;
    gboolean ok = g_subprocess_communicate_utf8(process, rows ? rows : "",
                                                 NULL, &output, NULL, &error);
    char *choice = NULL;
    if (ok && g_subprocess_get_successful(process) && output) {
        g_strstrip(output);
        if (*output) choice = g_strdup(output);
    }
    if (error) g_clear_error(&error);
    g_free(output);
    g_object_unref(process);
    return choice;
}

static void notify_user(const char *title, const char *body) {
    char *args[] = { "notify-send", "-a", "Bluetooth", (char *)title, (char *)body, NULL };
    GError *error = NULL;
    g_spawn_async(NULL, args, NULL, G_SPAWN_SEARCH_PATH,
                  NULL, NULL, NULL, &error);
    g_clear_error(&error);
}

static gboolean device_matches(PairContext *context, const char *path,
                               GDBusMethodInvocation *invocation) {
    if (g_strcmp0(path, context->path) == 0) return TRUE;
    g_dbus_method_invocation_return_dbus_error(invocation,
        "org.bluez.Error.Rejected", "Unexpected Bluetooth device");
    return FALSE;
}

static void reject(GDBusMethodInvocation *invocation) {
    g_dbus_method_invocation_return_dbus_error(invocation,
        "org.bluez.Error.Rejected", "Pairing canceled");
}

static void show_passkey(PairContext *context, const char *code) {
    if (context->display) return;
    char *prompt = g_strdup_printf("Type %s on %s, then Enter", code, context->label);
    const char *args[] = { "wofi", "--dmenu", "--prompt", prompt,
                           "--width", "550", "--lines", "1",
                           "--no-custom-entry", NULL };
    GError *error = NULL;
    context->display = g_subprocess_newv(args,
        G_SUBPROCESS_FLAGS_STDIN_PIPE | G_SUBPROCESS_FLAGS_STDOUT_SILENCE |
        G_SUBPROCESS_FLAGS_STDERR_SILENCE, &error);
    g_free(prompt);
    if (!context->display) {
        g_clear_error(&error);
        notify_user("Bluetooth pairing code", code);
        return;
    }
    GOutputStream *input = g_subprocess_get_stdin_pipe(context->display);
    const char *message = "Waiting for keyboard…\n";
    g_output_stream_write_all(input, message, strlen(message), NULL, NULL, NULL);
    g_output_stream_close(input, NULL, NULL);
}

static void agent_call(GDBusConnection *connection, const char *sender,
                       const char *object_path, const char *interface_name,
                       const char *method_name, GVariant *parameters,
                       GDBusMethodInvocation *invocation, gpointer user_data) {
    (void)connection;
    (void)sender;
    (void)object_path;
    (void)interface_name;
    PairContext *context = user_data;
    const char *path = NULL;

    if (g_strcmp0(method_name, "Release") == 0 ||
        g_strcmp0(method_name, "Cancel") == 0) {
        g_dbus_method_invocation_return_value(invocation, NULL);
        return;
    }
    g_variant_get_child(parameters, 0, "&o", &path);
    if (!device_matches(context, path, invocation)) return;

    if (g_strcmp0(method_name, "RequestPinCode") == 0 ||
        g_strcmp0(method_name, "RequestPasskey") == 0) {
        char *prompt = g_strdup_printf("PIN / passkey for %s", context->label);
        char *answer = wofi_menu(prompt, "", TRUE);
        g_free(prompt);
        if (!answer || !*answer || strlen(answer) > 16) {
            reject(invocation);
        } else if (g_strcmp0(method_name, "RequestPinCode") == 0) {
            g_dbus_method_invocation_return_value(invocation, g_variant_new("(s)", answer));
        } else {
            char *end = NULL;
            guint64 value = g_ascii_strtoull(answer, &end, 10);
            if (*end || value > 999999) reject(invocation);
            else g_dbus_method_invocation_return_value(invocation,
                                                       g_variant_new("(u)", (guint)value));
        }
        g_free(answer);
        return;
    }

    if (g_strcmp0(method_name, "DisplayPinCode") == 0 ||
        g_strcmp0(method_name, "DisplayPasskey") == 0) {
        char *code = NULL;
        if (g_strcmp0(method_name, "DisplayPinCode") == 0) {
            const char *pin = NULL;
            g_variant_get(parameters, "(&o&s)", &path, &pin);
            code = g_strdup(pin);
        } else {
            guint passkey = 0;
            guint16 entered = 0;
            g_variant_get(parameters, "(&ouq)", &path, &passkey, &entered);
            (void)entered;
            code = g_strdup_printf("%06u", passkey);
        }
        if (g_strcmp0(context->shown_code, code) != 0) {
            show_passkey(context, code);
            g_free(context->shown_code);
            context->shown_code = g_strdup(code);
        }
        g_free(code);
        g_dbus_method_invocation_return_value(invocation, NULL);
        return;
    }

    if (g_strcmp0(method_name, "RequestConfirmation") == 0 ||
        g_strcmp0(method_name, "RequestAuthorization") == 0) {
        char *prompt = NULL;
        if (g_strcmp0(method_name, "RequestConfirmation") == 0) {
            guint passkey = 0;
            g_variant_get(parameters, "(&ou)", &path, &passkey);
            prompt = g_strdup_printf("Confirm %06u on %s?", passkey, context->label);
        } else {
            prompt = g_strdup_printf("Pair with %s?", context->label);
        }
        char *answer = wofi_menu(prompt, "Allow\nReject\n", FALSE);
        g_free(prompt);
        if (g_strcmp0(answer, "Allow") == 0)
            g_dbus_method_invocation_return_value(invocation, NULL);
        else
            reject(invocation);
        g_free(answer);
        return;
    }

    if (g_strcmp0(method_name, "AuthorizeService") == 0) {
        g_dbus_method_invocation_return_value(invocation, NULL);
        return;
    }
    g_dbus_method_invocation_return_dbus_error(invocation,
        "org.bluez.Error.Rejected", "Unsupported pairing request");
}

static const char agent_xml[] =
    "<node><interface name='org.bluez.Agent1'>"
    "<method name='Release'/>"
    "<method name='RequestPinCode'><arg type='o' direction='in'/><arg type='s' direction='out'/></method>"
    "<method name='DisplayPinCode'><arg type='o' direction='in'/><arg type='s' direction='in'/></method>"
    "<method name='RequestPasskey'><arg type='o' direction='in'/><arg type='u' direction='out'/></method>"
    "<method name='DisplayPasskey'><arg type='o' direction='in'/><arg type='u' direction='in'/><arg type='q' direction='in'/></method>"
    "<method name='RequestConfirmation'><arg type='o' direction='in'/><arg type='u' direction='in'/></method>"
    "<method name='RequestAuthorization'><arg type='o' direction='in'/></method>"
    "<method name='AuthorizeService'><arg type='o' direction='in'/><arg type='s' direction='in'/></method>"
    "<method name='Cancel'/>"
    "</interface></node>";

static const GDBusInterfaceVTable agent_vtable = { agent_call, NULL, NULL, { 0 } };

static void pair_finished(GObject *source, GAsyncResult *result, gpointer data) {
    PairContext *context = data;
    GVariant *reply = g_dbus_connection_call_finish(G_DBUS_CONNECTION(source),
                                                     result, &context->pair_error);
    if (reply) g_variant_unref(reply);
    g_main_loop_quit(context->loop);
}

static gboolean pair_device(GDBusConnection *bus, DeviceInfo *device) {
    GError *error = NULL;
    GDBusNodeInfo *node = g_dbus_node_info_new_for_xml(agent_xml, &error);
    if (!node) goto fail;

    PairContext context = {
        .bus = bus, .path = device->path, .label = device->name,
        .loop = g_main_loop_new(NULL, FALSE)
    };
    guint registration = g_dbus_connection_register_object(bus, AGENT_PATH,
        node->interfaces[0], &agent_vtable, &context, NULL, &error);
    if (!registration) {
        g_main_loop_unref(context.loop);
        g_dbus_node_info_unref(node);
        goto fail;
    }
    GVariant *reply = call_bluez(bus, "/org/bluez", "org.bluez.AgentManager1",
        "RegisterAgent", g_variant_new("(os)", AGENT_PATH, "KeyboardDisplay"),
        10000, &error);
    if (!reply) {
        g_dbus_connection_unregister_object(bus, registration);
        g_main_loop_unref(context.loop);
        g_dbus_node_info_unref(node);
        goto fail;
    }
    g_variant_unref(reply);

    g_dbus_connection_call(bus, BLUEZ, device->path, DEVICE, "Pair", NULL, NULL,
        G_DBUS_CALL_FLAGS_NONE, 90000, NULL, pair_finished, &context);
    g_main_loop_run(context.loop);
    if (context.pair_error) {
        error = context.pair_error;
    } else {
        reply = call_bluez(bus, device->path, PROPERTIES, "Set",
            g_variant_new("(ssv)", DEVICE, "Trusted", g_variant_new_boolean(TRUE)),
            10000, &error);
        if (reply) g_variant_unref(reply);
    }

    reply = call_bluez(bus, "/org/bluez", "org.bluez.AgentManager1",
        "UnregisterAgent", g_variant_new("(o)", AGENT_PATH), 10000, NULL);
    if (reply) g_variant_unref(reply);
    g_dbus_connection_unregister_object(bus, registration);
    if (context.display) {
        g_subprocess_force_exit(context.display);
        g_subprocess_wait(context.display, NULL, NULL);
        g_object_unref(context.display);
    }
    g_main_loop_unref(context.loop);
    g_dbus_node_info_unref(node);
    g_free(context.shown_code);
    if (error) goto fail;

    reply = call_bluez(bus, device->path, DEVICE, "Connect", NULL, 20000, NULL);
    if (reply) g_variant_unref(reply);
    notify_user("Bluetooth", "Device paired");
    return TRUE;

fail:
    if (error) {
        notify_user("Bluetooth error", error->message);
        g_printerr("Bluetooth error: %s\n", error->message);
        g_error_free(error);
    }
    return FALSE;
}

static DeviceInfo *choose_device(Snapshot *snapshot, gboolean paired,
                                 const char *prompt) {
    GString *rows = g_string_new("");
    for (guint i = 0; i < snapshot->devices->len; i++) {
        DeviceInfo *device = g_ptr_array_index(snapshot->devices, i);
        if (device->paired == paired &&
            g_str_has_prefix(device->path, snapshot->adapter)) {
            g_string_append_printf(rows, "%s\n", device->row);
        }
    }
    if (rows->len == 0) {
        g_string_free(rows, TRUE);
        notify_user("Bluetooth", paired ? "No paired devices" : "No new devices found");
        return NULL;
    }
    char *choice = wofi_menu(prompt, rows->str, FALSE);
    g_string_free(rows, TRUE);
    DeviceInfo *selected = NULL;
    if (choice) {
        for (guint i = 0; i < snapshot->devices->len; i++) {
            DeviceInfo *device = g_ptr_array_index(snapshot->devices, i);
            if (device->paired == paired && g_strcmp0(choice, device->row) == 0) {
                selected = device;
                break;
            }
        }
    }
    g_free(choice);
    return selected;
}

static gboolean run_menu(GDBusConnection *bus) {
    GError *error = NULL;
    Snapshot *snapshot = read_snapshot(bus, &error);
    if (!snapshot) goto fail;
    if (!snapshot->adapter) {
        notify_user("Bluetooth", "No Bluetooth adapter found");
        snapshot_free(snapshot);
        return FALSE;
    }

    const char *power_action = snapshot->powered
        ? "Bluetooth: turn off" : "Bluetooth: turn on";
    GString *options = g_string_new(power_action);
    g_string_append_c(options, '\n');
    if (snapshot->powered) {
        for (guint i = 0; i < snapshot->devices->len; i++) {
            DeviceInfo *device = g_ptr_array_index(snapshot->devices, i);
            if (device->paired && g_str_has_prefix(device->path, snapshot->adapter))
                g_string_append_printf(options, "%s\n", device->row);
        }
        g_string_append(options, "Scan and pair a new device (8s)\n");
    }
    char *action = wofi_menu("Bluetooth", options->str, FALSE);
    g_string_free(options, TRUE);
    if (!action) {
        snapshot_free(snapshot);
        return TRUE;
    }
    if (g_strcmp0(action, power_action) == 0) {
        GVariant *reply = call_bluez(bus, snapshot->adapter, PROPERTIES, "Set",
            g_variant_new("(ssv)", ADAPTER, "Powered",
                          g_variant_new_boolean(!snapshot->powered)),
            10000, &error);
        if (reply) g_variant_unref(reply);
    } else if (g_strcmp0(action, "Scan and pair a new device (8s)") == 0) {
        GVariant *reply = call_bluez(bus, snapshot->adapter, ADAPTER,
                                    "StartDiscovery", NULL, 10000, &error);
        if (reply) {
            g_variant_unref(reply);
            notify_user("Bluetooth", "Scanning for nearby devices for 8 seconds");
            g_usleep(SCAN_SECONDS * G_USEC_PER_SEC);
            reply = call_bluez(bus, snapshot->adapter, ADAPTER,
                               "StopDiscovery", NULL, 10000, NULL);
            if (reply) g_variant_unref(reply);
            Snapshot *scanned = read_snapshot(bus, &error);
            if (scanned) {
                DeviceInfo *device = choose_device(scanned, FALSE, "Pair new device");
                if (device) pair_device(bus, device);
                snapshot_free(scanned);
            }
        }
    } else {
        for (guint i = 0; i < snapshot->devices->len; i++) {
            DeviceInfo *device = g_ptr_array_index(snapshot->devices, i);
            if (device->paired && g_strcmp0(action, device->row) == 0) {
                GVariant *reply = call_bluez(bus, device->path, DEVICE,
                    device->connected ? "Disconnect" : "Connect", NULL, 20000, &error);
                if (reply) g_variant_unref(reply);
                break;
            }
        }
    }
    g_free(action);
    snapshot_free(snapshot);
    if (!error) return TRUE;

fail:
    if (error) {
        notify_user("Bluetooth error", error->message);
        g_printerr("Bluetooth error: %s\n", error->message);
        g_error_free(error);
    }
    return FALSE;
}

int main(int argc, char **argv) {
    gboolean waybar = argc == 2 && g_strcmp0(argv[1], "--waybar") == 0;
    if (argc > 1 && !waybar) {
        g_printerr("Usage: %s [--waybar]\n", argv[0]);
        return 2;
    }
    GError *error = NULL;
    GDBusConnection *bus = g_bus_get_sync(G_BUS_TYPE_SYSTEM, NULL, &error);
    if (!bus) {
        if (waybar) {
            puts("{\"text\":\"\"}");
        } else {
            g_printerr("Bluetooth error: %s\n", error->message);
        }
        g_clear_error(&error);
        return waybar ? 0 : 1;
    }
    if (waybar) {
        if (!bluez_is_running(bus)) {
            puts("{\"text\":\"\"}");
            g_object_unref(bus);
            return 0;
        }
        Snapshot *snapshot = read_snapshot(bus, &error);
        if (snapshot) {
            print_waybar(snapshot);
            snapshot_free(snapshot);
        } else {
            puts("{\"text\":\"\"}");
            g_clear_error(&error);
        }
        g_object_unref(bus);
        return 0;
    }

    const char *runtime = g_getenv("XDG_RUNTIME_DIR");
    if (!runtime) runtime = "/tmp";
    char *lock_path = g_strdup_printf("%s/waybar-bluetooth-menu-%u.lock",
                                      runtime, (unsigned)getuid());
    int lock = open(lock_path, O_CREAT | O_RDWR, 0600);
    g_free(lock_path);
    if (lock < 0 || flock(lock, LOCK_EX | LOCK_NB) != 0) {
        if (lock >= 0) close(lock);
        g_object_unref(bus);
        return 0;
    }
    gboolean ok = run_menu(bus);
    close(lock);
    g_object_unref(bus);
    return ok ? 0 : 1;
}
