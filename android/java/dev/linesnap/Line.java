package dev.linesnap;

import android.graphics.Point;
import com.ratta.supernote.plugincommon.data.common.PenInfo;
import com.ratta.supernote.plugincommon.data.common.trail.Geometry;
import java.util.ArrayList;
import java.util.List;

/** A line that the pen has drawn, as `Snapper.nextEvent` returns it. */
final class Line {
    private static final int MIN_THICKNESS = 100;
    private static final int MARKER = 11;
    /** The thickness of the marker that `Snapper.draw` counts on. */
    private static final int MARKER_THICKNESS = 100;

    /** For `Snapper.added`. */
    final int id;
    /** As x, y, x, y. */
    final int[] ends;
    /** How long changes took to show, for the log. */
    final String timing;

    Line(int[] result) {
        id = result[0];
        ends = new int[] {result[1], result[2], result[3], result[4]};
        timing = result[7] + " changes, shown after " + result[5] + " us, at most " + result[6];
    }

    static int thickness(PenInfo pen) {
        return Math.max(pen.width, MIN_THICKNESS);
    }

    /** A single element in any style, so that the eraser removes all of the line at once. */
    Geometry toGeometry(int settings, int template, PenInfo pen) {
        int[] path = Snapper.draw(ends, settings, template, thickness(pen));
        Geometry geometry = new Geometry();
        geometry.setType("straightLine");
        geometry.setPenColor(pen.color);
        if (path == null) {
            // Strokes and geometries number the pressure pen differently.
            geometry.setPenType(pen.type == 1 ? 16 : pen.type);
            geometry.setPenWidth(thickness(pen));
            geometry.setPoints(toPoints(ends));
        } else {
            geometry.setPenType(MARKER);
            geometry.setPenWidth(MARKER_THICKNESS);
            geometry.setPoints(toPoints(path));
        }
        return geometry;
    }

    private static List<Point> toPoints(int[] path) {
        List<Point> points = new ArrayList<>();
        for (int i = 0; i < path.length; i += 2) {
            points.add(new Point(path[i], path[i + 1]));
        }
        return points;
    }
}
