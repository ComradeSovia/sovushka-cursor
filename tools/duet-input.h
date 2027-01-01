// The sender provides mouse coordinates, a clock and a reference result.
// The desktop state machine on this side receives only the input data.
// Both processes run in an offline context with no system event taps.
static void interactions(Renderer *render, CGContextRef skybox, CGContextRef ctx, CGContextRef win) {
    FILE *csv = fopen("work/typing/gesture-comparison.csv", "wb");
    checkWindow(csv != NULL, @"No output for interaction trace");
    fputs("chapter,frame,time_ms,kind,hot_x,hot_y,body_x,body_y,cell,face,act,"
          "metal_pixels,windows_pixels,mask_iou,centroid_gap_px\n", csv);
    CGContextRef mac = canvas(720, 680);
    const int count[] = {179, 260, 232, 169};
    const int capture[] = {132, 218, 201, 92};
    NSArray *prompts = @[ @"Three quick clicks", @"Hold and drag", @"Two little escapes", @"One gentle nudge" ];
    NSArray *responses = @[ @"A proud wink", @"Catching her breath", @"Ready to pounce", @"Still sleepy" ];
    for (int row = 0; row < 4; ++row) {
        reset_motion();
        show_marble(1);
        ball_diameter(22);
        int presses = 0, last = -100, first = -1;
        BOOL held = NO;
        for (int i = 0; i < count[row]; ++i) @autoreleasepool {
            int32_t fields[11];
            checkWindow(fread(fields, sizeof(int32_t), 11, stdin) == 11, @"Missing gesture packet");
            int ms = fields[0], k = fields[1], x = fields[2], y = fields[3];
            double t = ms * .001, scale = fields[9] * .01;
            if (k == 5) {
                input_event(k, x, -y, 0.);
                if (t > 0.)
                    sample_frame(0., 139., 0, -1080., 1920., 0);
            } else if (k >= 0) {
                input_event(k, x, -y, t);
            }
            Output p = sample_frame(t, 139., 0, -1080., 1920., 0);
            Pose pose = pose_for(t);
            double cx = p.x + 139. * .75, cy = -p.y - 139. * .75;
            checkWindow(p.hot_x == x && p.hot_y == -y, @"Hotspot drift");
            checkWindow(fabs(cx - fields[5]) <= .501 && fabs(cy - fields[6]) <= .501,
                        @"Gesture position mismatch");
            checkWindow(p.frame == fields[4], @"Gesture pose mismatch");
            checkWindow(!fields[10] || (p.frame >= 180 && fields[10] == row + 1),
                        @"Unexpected reaction");
            fprintf(csv, "%d,%d,%d,%d,%d,%d,%.4f,%.4f,%d,%d,%d,", row + 1, i, ms, k, x, y,
                    cx, cy, p.frame, (int)pose.state[1], fields[10]);
            checkWindow(fread(CGBitmapContextGetData(win), 4, 720 * 680, stdin) == 720 * 680,
                        @"Missing gesture image");
            memcpy(CGBitmapContextGetData(ctx), CGBitmapContextGetData(skybox), 1440 * 900 * 4);
            composite(ctx, win, CGRectMake(720, 142, 720, 680));
            double dx = p.hot_x + p.ball_x - cx, dy = p.hot_y - p.ball_y + cy;
            NSPoint center = NSMakePoint(cx * scale - fields[7], 680. - cy * scale + fields[8]);
            NSPoint hot = NSMakePoint(center.x + dx * scale, center.y + dy * scale);
            Ball material = {{p.spin[0], p.spin[1], p.spin[2], p.spin[3]},
                             {dx / 139., -dy / 139., 11. / 139., 5.4},
                             {5.4 / render.orb.drawableSize.width, 0, p.squash, 1},
                             {p.form[0], p.form[1], p.form[2], p.form[3]}};
            render.ball = material;
            checkWindow([render draw:pose], @"Gesture draw failed");
            CGContextClearRect(mac, CGRectMake(0, 0, 720, 680));
            [render drawProof:mac center:center pointer:hot height:139. * scale ball:22. * scale];
            if (!compareFrames(mac, win, csv, 4800)) {
                fprintf(stderr, "Comparison failed at chapter %d, frame %d.\n", row + 1, i);
                checkWindow(NO, @"Inconsistent interaction masks");
            }
            composite(ctx, mac, CGRectMake(0, 142, 720, 680));
            if (k == 1 || (row >= 2 && k == 0)) {
                ++presses;
                last = i;
            }
            if (k == 1 || k == 2)
                held = k == 1;
            if (fields[10] && first < 0)
                first = i;
            BOOL reacted = first >= 0;
            BOOL active = held || i - last < 7;
            NSString *title = reacted ? responses[row] : prompts[row];
            unsigned ink = reacted ? 0x254638 : 0x543b34;
            pill(559, 204, 322, 58, inkColor(reacted ? 0xd7f0e2 : 0xfff8ec));
            for (int step = 0; step < (int[]){3, 1, 2, 1}[row]; ++step) {
                BOOL done = step < presses;
                CGFloat d = done && active && step == presses - 1 ? 17 : 13;
                pill(589 + 20 * step - d / 2, 233 - d / 2, d, d,
                     inkColor(done ? (reacted ? 0x347154 : 0xd84f38) : 0xe9d2c2));
            }
            label(title, 655, 219, 20, ink, NO);
            footer(row, (double)i / count[row], 4);
            if (i == capture[row])
                savePNG(ctx, [NSString stringWithFormat:@"reports/0.9.0/gesture-%d.png", row + 1]);
            checkWindow(fwrite(CGBitmapContextGetData(ctx), 4, 1440 * 900, stdout) == 1440 * 900,
                        @"Gesture output failed");
        }
        checkWindow(first >= 0, @"Reaction never triggered");
    }
    CGContextRelease(mac);
    checkWindow(getchar() == EOF && fclose(csv) == 0, @"Unexpected gesture data");
}
