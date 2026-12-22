/// Area-averages a square premultiplied BGRA bitmap down to `target` pixels, so
/// small icons stay even instead of skipping source pixels.
pub fn downscale(src: &[u8], side: usize, target: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(target * target * 4);
    // Coordinates are kept in units of 1/target source pixels to stay integral.
    let span = |i: usize| {
        let (start, end) = (i * side, (i + 1) * side);
        (start / target..end.div_ceil(target))
            .map(move |p| (p, end.min((p + 1) * target) - start.max(p * target)))
    };
    let area = (side * side) as u64;
    for y in 0..target {
        for x in 0..target {
            let mut sum = [0u64; 4];
            for (sy, wy) in span(y) {
                for (sx, wx) in span(x) {
                    let p = (sy * side + sx) * 4;
                    for (total, value) in sum.iter_mut().zip(&src[p..p + 4]) {
                        *total += u64::from(*value) * (wx * wy) as u64;
                    }
                }
            }
            out.extend(sum.map(|v| ((v + area / 2) / area) as u8));
        }
    }
    out
}
