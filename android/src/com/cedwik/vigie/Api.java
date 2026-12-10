package com.cedwik.vigie;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.text.NumberFormat;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** Connexion au serveur Vigie : réglages, choix de l'adresse qui répond, lecture des favoris. */
final class Api {
    static final String PREFS = "vigie";

    /** Une ligne du widget. */
    static final class Fav {
        String symbol, label, name, price, change;
        double pct;
        android.graphics.Bitmap logo;
    }

    static SharedPreferences prefs(Context c) { return c.getSharedPreferences(PREFS, Context.MODE_PRIVATE); }
    static String local(Context c) { return clean(prefs(c).getString("url_local", "")); }
    static String remote(Context c) { return clean(prefs(c).getString("url_remote", "")); }
    static String code(Context c) { return prefs(c).getString("code", ""); }
    static boolean configured(Context c) { return secure(local(c)) && (remote(c).isEmpty() || secure(remote(c))) && !code(c).isEmpty(); }

    /** Seules les adresses https sont acceptées : identifiants et jeton ne circulent jamais en clair. */
    static boolean secure(String u) { return u != null && u.toLowerCase(java.util.Locale.ROOT).startsWith("https://"); }

    static String clean(String u) {
        u = u == null ? "" : u.trim();
        while (u.endsWith("/")) u = u.substring(0, u.length() - 1);
        if (!u.isEmpty() && !u.startsWith("http")) u = "https://" + u;
        return u;
    }

    /** Résultat d'un test de connexion. */
    static final int OK = 0, UNREACHABLE = 1, BAD_CODE = 2;

    /** Teste une adresse : renvoie OK, UNREACHABLE ou BAD_CODE. */
    static int test(String base, String code, int timeoutMs) {
        if (base.isEmpty()) return UNREACHABLE;
        try {
            HttpURLConnection h = open(base + "/api/auth/check", code, timeoutMs);
            int s = h.getResponseCode();
            h.disconnect();
            return s == 200 ? OK : s == 401 ? BAD_CODE : UNREACHABLE;
        } catch (Exception e) {
            return UNREACHABLE;
        }
    }

    /** Adresse qui répond (maison d'abord, puis extérieur), ou null. */
    static String reachable(Context c) {
        String code = code(c);
        String last = prefs(c).getString("last_ok", "");
        // on retente en premier l'adresse qui a marché la dernière fois
        String[] order = last.equals(remote(c)) && !last.isEmpty()
                ? new String[]{remote(c), local(c)} : new String[]{local(c), remote(c)};
        for (String b : order) {
            if (b.isEmpty()) continue;
            int t = test(b, code, b.equals(local(c)) ? 2500 : 6000);
            if (t == OK) {
                prefs(c).edit().putString("last_ok", b).apply();
                return b;
            }
        }
        return null;
    }

    static HttpURLConnection open(String url, String code, int timeoutMs) throws Exception {
        HttpURLConnection h = (HttpURLConnection) new URL(url).openConnection();
        h.setConnectTimeout(timeoutMs);
        h.setReadTimeout(timeoutMs * 2);
        h.setRequestProperty("X-Vigie-Code", code);
        h.setRequestProperty("Accept", "application/json");
        return h;
    }

    /** Résultat d'une connexion par identifiant : jeton, ou erreur. */
    static final class Login {
        String token;
        int status = UNREACHABLE; // OK, UNREACHABLE ou BAD_CODE (identifiant / mot de passe refusé)
        String error = "";
    }

    /** Connexion par identifiant et mot de passe : le serveur renvoie un jeton qui remplace le code. */
    static Login login(String base, String user, String pass, int timeoutMs) {
        Login r = new Login();
        if (base.isEmpty()) return r;
        try {
            HttpURLConnection h = (HttpURLConnection) new URL(base + "/api/account/login").openConnection();
            h.setConnectTimeout(timeoutMs);
            h.setReadTimeout(timeoutMs * 3);
            h.setRequestMethod("POST");
            h.setDoOutput(true);
            h.setRequestProperty("Content-Type", "application/json");
            JSONObject body = new JSONObject();
            body.put("username", user);
            body.put("password", pass);
            body.put("device", "Android " + android.os.Build.MODEL);
            h.getOutputStream().write(body.toString().getBytes("UTF-8"));
            int s = h.getResponseCode();
            InputStream in = s < 400 ? h.getInputStream() : h.getErrorStream();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            if (in != null) {
                byte[] buf = new byte[4096];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            }
            h.disconnect();
            JSONObject j = out.size() > 0 ? new JSONObject(out.toString("UTF-8")) : new JSONObject();
            if (s == 200 && j.optString("token").length() == 64) {
                r.token = j.getString("token");
                r.status = OK;
            } else if (s == 401 || s == 429) {
                r.status = BAD_CODE;
                r.error = j.optString("error");
            }
        } catch (Exception e) {
            r.status = UNREACHABLE;
        }
        return r;
    }

    static String get(String base, String path, String code) throws Exception {
        HttpURLConnection h = open(base + path, code, 6000);
        try {
            if (h.getResponseCode() != 200) throw new Exception("HTTP " + h.getResponseCode());
            InputStream in = h.getInputStream();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            return out.toString("UTF-8");
        } finally {
            h.disconnect();
        }
    }

    /** Liste de suivi avec les cours : les favoris d'abord, puis le reste. */
    static List<Fav> favorites(Context c, String base, int max) throws Exception {
        String code = code(c);
        JSONArray watch = new JSONArray(get(base, "/api/watchlist", code));
        List<JSONObject> chosen = new ArrayList<>();
        for (int pass = 0; pass < 2; pass++) {
            for (int i = 0; i < watch.length(); i++) {
                JSONObject w = watch.getJSONObject(i);
                if (w.optBoolean("fav") == (pass == 0)) chosen.add(w);
            }
        }
        if (chosen.size() > max) chosen = chosen.subList(0, max);
        List<Fav> out = new ArrayList<>();
        if (chosen.isEmpty()) return out;

        StringBuilder syms = new StringBuilder();
        for (JSONObject w : chosen) {
            if (syms.length() > 0) syms.append(',');
            syms.append(w.getString("symbol"));
        }
        JSONObject quotes = new JSONObject(get(base, "/api/quotes?symbols=" + URLEncoder.encode(syms.toString(), "UTF-8"), code));
        for (JSONObject w : chosen) {
            String s = w.getString("symbol");
            Fav f = new Fav();
            f.symbol = s;
            f.label = s.startsWith("BINANCE:") ? s.substring(8) : s;
            f.name = w.optString("name", "");
            JSONObject q = quotes.optJSONObject(s);
            if (q != null) {
                double p = q.getDouble("price");
                f.pct = q.optDouble("change_pct", 0);
                // variation en valeur, déduite du prix et du pourcentage
                double delta = f.pct > -100 ? p * f.pct / (100 + f.pct) : 0;
                f.price = price(p) + currency(q.optString("currency"));
                f.change = (delta >= 0 ? "+" : "\u2212") + price(Math.abs(delta)) + "  " + String.format(Locale.getDefault(), "%+.2f %%", f.pct).replace('-', '\u2212');
            } else {
                f.price = "…";
                f.change = "";
            }
            out.add(f);
        }
        return out;
    }

    static String price(double p) {
        int dec = p >= 10000 ? 0 : p >= 1 ? 2 : p >= 0.01 ? 4 : 6;
        NumberFormat nf = NumberFormat.getNumberInstance(Locale.getDefault());
        nf.setMinimumFractionDigits(dec);
        nf.setMaximumFractionDigits(dec);
        return nf.format(p);
    }

    static String currency(String c) {
        switch (c) {
            case "EUR": return " €";
            case "USD": return " $";
            case "GBP": return " £";
            default: return c.isEmpty() ? "" : " " + c;
        }
    }

    private Api() {}
}
