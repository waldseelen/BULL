use bull::downscale;

#[test]
fn downscale_averages_every_source_pixel() {
    // 2×2 to 1×1: the mean of all four, not one sample.
    let src = [[0; 4], [100; 4], [200; 4], [255; 4]].concat();
    assert_eq!(downscale(&src, 2, 1), [139; 4]);
    // 3×3 to 2×2: the middle row and column are split between neighbours.
    let flat = [[10, 20, 30, 40]; 9].concat();
    assert_eq!(downscale(&flat, 3, 2), [[10, 20, 30, 40]; 4].concat());
    assert_eq!(downscale(&src, 2, 2), src);
}
