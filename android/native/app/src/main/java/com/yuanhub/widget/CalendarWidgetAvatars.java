package com.yuanhub.widget;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.Shader;
import android.util.AtomicFile;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.UUID;
import org.json.JSONArray;
import org.json.JSONObject;

final class CalendarWidgetAvatars {
    private static final int SIZE = 96;

    static JSONObject find(JSONArray catalog, String game, String name) {
        JSONObject match = null;
        for (int i = 0; i < catalog.length(); i++) {
            JSONObject entry = catalog.optJSONObject(i);
            if (entry == null || !name.equals(entry.optString("name").trim())) continue;
            JSONArray games = entry.optJSONArray("games");
            for (int j = 0; games != null && j < games.length(); j++) {
                if (!game.equals(games.optString(j))) continue;
                if (match != null) return null;
                match = entry;
                break;
            }
        }
        return match;
    }

    static String key(String url, String version) {
        return UUID.nameUUIDFromBytes((url + "#" + version).getBytes(StandardCharsets.UTF_8)).toString();
    }

    static Bitmap read(Context context, String key) {
        if (!key.matches("[a-f0-9-]{36}")) return null;
        File file = file(context, key);
        return file.isFile() ? BitmapFactory.decodeFile(file.getPath()) : null;
    }

    static boolean save(Context context, String key, byte[] webp) throws IOException {
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(webp, 0, webp.length, options);
        if (!"image/webp".equals(options.outMimeType) || options.outWidth <= 0 || options.outHeight <= 0
            || options.outWidth > 4096 || options.outHeight > 4096) return false;
        int side = Math.min(options.outWidth, options.outHeight);
        options.inSampleSize = Math.max(1, Integer.highestOneBit(side / SIZE));
        options.inJustDecodeBounds = false;
        Bitmap source = BitmapFactory.decodeByteArray(webp, 0, webp.length, options);
        if (source == null) return false;

        Bitmap result = Bitmap.createBitmap(SIZE, SIZE, Bitmap.Config.ARGB_8888);
        BitmapShader shader = new BitmapShader(source, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP);
        float scale = (float) SIZE / Math.min(source.getWidth(), source.getHeight());
        Matrix crop = new Matrix();
        crop.setScale(scale, scale);
        crop.postTranslate((SIZE - source.getWidth() * scale) / 2, (SIZE - source.getHeight() * scale) / 2);
        shader.setLocalMatrix(crop);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
        paint.setShader(shader);
        new Canvas(result).drawCircle(SIZE / 2f, SIZE / 2f, SIZE / 2f, paint);
        source.recycle();

        AtomicFile file = new AtomicFile(file(context, key));
        FileOutputStream output = file.startWrite();
        try {
            if (!result.compress(Bitmap.CompressFormat.PNG, 100, output)) throw new IOException("Avatar encoding failed");
            file.finishWrite(output);
        } catch (IOException e) {
            file.failWrite(output);
            throw e;
        } finally {
            result.recycle();
        }
        return true;
    }

    private static File file(Context context, String key) {
        return new File(new File(context.getCacheDir(), "calendar-widget-avatars"), key + ".png");
    }

    private CalendarWidgetAvatars() {}
}
