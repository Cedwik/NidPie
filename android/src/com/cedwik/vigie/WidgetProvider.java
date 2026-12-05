package com.cedwik.vigie;

import android.app.PendingIntent;
import android.app.job.JobInfo;
import android.app.job.JobScheduler;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.view.View;
import android.widget.RemoteViews;

import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/** Widget « Vigie, favoris » : cours et variation des favoris. */
public class WidgetProvider extends AppWidgetProvider {
    static final String ACTION_REFRESH = "com.cedwik.vigie.REFRESH";
    private static final int JOB_ID = 42;
    private static final int[] ROWS = {R.id.row1, R.id.row2, R.id.row3, R.id.row4, R.id.row5, R.id.row6};
    private static final int[] SYMS = {R.id.sym1, R.id.sym2, R.id.sym3, R.id.sym4, R.id.sym5, R.id.sym6};
    private static final int[] PRICES = {R.id.price1, R.id.price2, R.id.price3, R.id.price4, R.id.price5, R.id.price6};
    private static final int[] CHGS = {R.id.chg1, R.id.chg2, R.id.chg3, R.id.chg4, R.id.chg5, R.id.chg6};

    @Override
    public void onUpdate(Context c, AppWidgetManager m, int[] ids) {
        schedule(c);
        update(c, goAsync());
    }

    @Override
    public void onEnabled(Context c) { schedule(c); }

    @Override
    public void onDisabled(Context c) {
        JobScheduler js = c.getSystemService(JobScheduler.class);
        if (js != null) js.cancel(JOB_ID);
    }

    @Override
    public void onReceive(Context c, Intent i) {
        if (ACTION_REFRESH.equals(i.getAction())) {
            update(c, goAsync());
            return;
        }
        super.onReceive(c, i);
    }

    /** Mise à jour toutes les 15 minutes environ (le minimum autorisé par Android). */
    static void schedule(Context c) {
        JobScheduler js = c.getSystemService(JobScheduler.class);
        if (js == null) return;
        js.schedule(new JobInfo.Builder(JOB_ID, new ComponentName(c, UpdateJob.class))
                .setPeriodic(15 * 60 * 1000L)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPersisted(true)
                .build());
    }

    static void refreshAll(Context c) {
        Intent i = new Intent(c, WidgetProvider.class).setAction(ACTION_REFRESH);
        c.sendBroadcast(i);
    }

    private static void update(Context c, PendingResult pr) {
        new Thread(() -> {
            try {
                render(c);
            } finally {
                if (pr != null) pr.finish();
            }
        }).start();
    }

    /** Lit les cours et redessine tous les widgets (à appeler hors du fil principal). */
    static void render(Context c) {
        AppWidgetManager m = AppWidgetManager.getInstance(c);
        int[] ids = m.getAppWidgetIds(new ComponentName(c, WidgetProvider.class));
        if (ids.length == 0) return;
        RemoteViews v = new RemoteViews(c.getPackageName(), R.layout.widget_vigie);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE;
        v.setOnClickPendingIntent(R.id.refresh, PendingIntent.getBroadcast(c, 0,
                new Intent(c, WidgetProvider.class).setAction(ACTION_REFRESH), flags));
        v.setOnClickPendingIntent(R.id.title, PendingIntent.getActivity(c, 100,
                new Intent(c, MainActivity.class), flags));

        if (!Api.configured(c)) {
            message(v, c.getString(R.string.widget_setup));
            v.setOnClickPendingIntent(R.id.message, PendingIntent.getActivity(c, 101, new Intent(c, SetupActivity.class), flags));
            m.updateAppWidget(ids, v);
            return;
        }
        v.setTextViewText(R.id.updated, "…");
        String base = Api.reachable(c);
        List<Api.Fav> favs = null;
        if (base != null) {
            try { favs = Api.favorites(c, base, ROWS.length); } catch (Exception ignored) { }
        }
        String now = new SimpleDateFormat("HH:mm", Locale.FRANCE).format(new Date());
        if (favs == null) {
            v.setTextViewText(R.id.updated, c.getString(R.string.widget_offline));
            // on garde les derniers cours affichés plutôt que de tout effacer
            m.partiallyUpdateAppWidget(ids, v);
            return;
        }
        v.setTextViewText(R.id.updated, c.getString(R.string.updated_at, now));
        if (favs.isEmpty()) {
            message(v, c.getString(R.string.widget_empty));
            v.setOnClickPendingIntent(R.id.message, PendingIntent.getActivity(c, 100, new Intent(c, MainActivity.class), flags));
        } else {
            v.setViewVisibility(R.id.message, View.GONE);
            int up = c.getColor(R.color.up), down = c.getColor(R.color.down), dim = c.getColor(R.color.text_dim);
            for (int i = 0; i < ROWS.length; i++) {
                if (i >= favs.size()) { v.setViewVisibility(ROWS[i], View.GONE); continue; }
                Api.Fav f = favs.get(i);
                v.setViewVisibility(ROWS[i], View.VISIBLE);
                v.setTextViewText(SYMS[i], f.label);
                v.setTextViewText(PRICES[i], f.price);
                v.setTextViewText(CHGS[i], f.change);
                v.setTextColor(CHGS[i], f.change.isEmpty() ? dim : f.pct >= 0 ? up : down);
                Intent open = new Intent(c, MainActivity.class).putExtra(MainActivity.EXTRA_SYMBOL, f.symbol);
                v.setOnClickPendingIntent(ROWS[i], PendingIntent.getActivity(c, 200 + i, open, flags));
            }
        }
        m.updateAppWidget(ids, v);
    }

    private static void message(RemoteViews v, String text) {
        for (int r : ROWS) v.setViewVisibility(r, View.GONE);
        v.setViewVisibility(R.id.message, View.VISIBLE);
        v.setTextViewText(R.id.message, text);
    }
}
