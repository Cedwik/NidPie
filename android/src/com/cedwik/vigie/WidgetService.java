package com.cedwik.vigie;

import android.appwidget.AppWidgetManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.widget.RemoteViews;
import android.widget.RemoteViewsService;

import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** Fournit les lignes de la liste défilante du widget. */
public class WidgetService extends RemoteViewsService {
    @Override
    public RemoteViewsFactory onGetViewFactory(Intent intent) {
        return new Factory(getApplicationContext());
    }

    static final class Factory implements RemoteViewsFactory {
        private static final int MAX = 40, LOGO_PX = 96;
        private static final Map<String, Bitmap> LOGOS = new HashMap<>();
        private final Context c;
        private List<Api.Fav> items = new ArrayList<>();

        Factory(Context c) { this.c = c; }

        @Override public void onCreate() { }
        @Override public void onDestroy() { }

        /** Appelé hors du fil principal : on peut lire le réseau ici. */
        @Override
        public void onDataSetChanged() {
            if (!Api.configured(c)) { items = new ArrayList<>(); return; }
            String base = Api.reachable(c);
            List<Api.Fav> fresh = null;
            if (base != null) {
                try { fresh = Api.favorites(c, base, MAX); } catch (Exception ignored) { }
            }
            String now = new SimpleDateFormat("HH:mm", Locale.getDefault()).format(new Date());
            String status;
            if (fresh != null) {
                for (Api.Fav f : fresh) {
                    f.logo = logo(base, f);
                    f.name = f.name.isEmpty() ? now : f.name + " · " + now;
                }
                items = fresh;
                status = c.getString(R.string.updated_at, now);
            } else {
                status = c.getString(R.string.widget_offline);   // on garde les derniers cours affichés
            }
            AppWidgetManager m = AppWidgetManager.getInstance(c);
            RemoteViews v = new RemoteViews(c.getPackageName(), R.layout.widget_vigie);
            v.setTextViewText(R.id.updated, status);
            m.partiallyUpdateAppWidget(m.getAppWidgetIds(new ComponentName(c, WidgetProvider.class)), v);
        }

        @Override public int getCount() { return items.size(); }

        @Override
        public RemoteViews getViewAt(int pos) {
            List<Api.Fav> list = items;
            if (pos < 0 || pos >= list.size()) return null;
            Api.Fav f = list.get(pos);
            RemoteViews r = new RemoteViews(c.getPackageName(), R.layout.widget_row);
            r.setTextViewText(R.id.sym, f.label);
            r.setTextViewText(R.id.name, f.name);
            r.setTextViewText(R.id.price, f.price);
            r.setTextViewText(R.id.chg, f.change);
            r.setTextColor(R.id.chg, c.getColor(f.change.isEmpty() ? R.color.text_dim : f.pct >= 0 ? R.color.up : R.color.down));
            if (f.logo != null) r.setImageViewBitmap(R.id.logo, f.logo);
            r.setOnClickFillInIntent(R.id.row_root, new Intent().putExtra(MainActivity.EXTRA_SYMBOL, f.symbol));
            return r;
        }

        @Override public RemoteViews getLoadingView() { return null; }
        @Override public int getViewTypeCount() { return 1; }
        @Override public long getItemId(int pos) { return pos; }
        @Override public boolean hasStableIds() { return false; }

        /** Logo rond du symbole (pris sur le serveur), ou pastille avec l'initiale. */
        private static Bitmap logo(String base, Api.Fav f) {
            Bitmap cached = LOGOS.get(f.symbol);
            if (cached != null) return cached;
            Bitmap src = null;
            boolean answered = false;
            try {
                HttpURLConnection h = (HttpURLConnection) new URL(base + "/api/logo?symbol=" + URLEncoder.encode(f.symbol, "UTF-8")).openConnection();
                h.setConnectTimeout(4000);
                h.setReadTimeout(6000);
                int code = h.getResponseCode();
                answered = true;
                if (code == 200) src = BitmapFactory.decodeStream(h.getInputStream());
                h.disconnect();
            } catch (Exception ignored) { }
            Bitmap out = Bitmap.createBitmap(LOGO_PX, LOGO_PX, Bitmap.Config.ARGB_8888);
            Canvas cv = new Canvas(out);
            Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
            float r = LOGO_PX / 2f;
            if (src != null) {
                p.setColor(Color.WHITE);
                cv.drawCircle(r, r, r, p);
                Bitmap scaled = Bitmap.createScaledBitmap(src, LOGO_PX, LOGO_PX, true);
                p.setShader(new BitmapShader(scaled, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP));
                cv.drawCircle(r, r, r, p);
            } else {
                String letter = f.label.replace("^", "").isEmpty() ? "?" : f.label.replace("^", "").substring(0, 1);
                float hue = Math.abs(f.label.hashCode() % 360);
                p.setColor(Color.HSVToColor(new float[]{hue, 0.45f, 0.45f}));
                cv.drawCircle(r, r, r, p);
                p.setColor(Color.WHITE);
                p.setTypeface(Typeface.DEFAULT_BOLD);
                p.setTextSize(LOGO_PX * 0.46f);
                p.setTextAlign(Paint.Align.CENTER);
                cv.drawText(letter, r, r - (p.descent() + p.ascent()) / 2f, p);
            }
            if (answered) LOGOS.put(f.symbol, out);   // pas de mise en cache si le réseau a échoué
            return out;
        }
    }
}
