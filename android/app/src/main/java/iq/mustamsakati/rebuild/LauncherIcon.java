package iq.mustamsakati.rebuild;

import android.content.ComponentName;
import android.content.Context;
import android.content.pm.PackageManager;
import android.os.Build;

import java.util.ArrayList;
import java.util.List;

final class LauncherIcon {
    static final List<String> COLORS = List.of("blue","violet","jade","coral","amber","rose","cyan","graphite");

    private static ComponentName component(Context context, String color) {
        return new ComponentName(context, context.getPackageName() + ".Printer_" + color);
    }

    static String selected(Context context) {
        PackageManager pm = context.getPackageManager();
        for (String color : COLORS) {
            if (pm.getComponentEnabledSetting(component(context, color))
                    == PackageManager.COMPONENT_ENABLED_STATE_ENABLED) return color;
        }
        return "graphite";
    }

    static void apply(Context context, String color) {
        if (!COLORS.contains(color)) throw new IllegalArgumentException("Unknown icon color");
        PackageManager pm = context.getPackageManager();
        int flags = PackageManager.DONT_KILL_APP;
        int on = PackageManager.COMPONENT_ENABLED_STATE_ENABLED;
        int off = PackageManager.COMPONENT_ENABLED_STATE_DISABLED;
        if (Build.VERSION.SDK_INT >= 33) {
            List<PackageManager.ComponentEnabledSetting> changes = new ArrayList<>();
            for (String item : COLORS) {
                changes.add(new PackageManager.ComponentEnabledSetting(component(context, item),
                        item.equals(color) ? on : off, flags));
            }
            pm.setComponentEnabledSettings(changes);
        } else {
            // Keep at least one entry point throughout an Android 12L update.
            pm.setComponentEnabledSetting(component(context, color), on, flags);
            for (String item : COLORS) if (!item.equals(color)) {
                pm.setComponentEnabledSetting(component(context, item), off, flags);
            }
        }
    }
}
