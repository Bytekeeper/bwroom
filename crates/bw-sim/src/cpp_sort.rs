//! libstdc++'s `std::sort`. It is unstable, so equal elements end in an order only this exact
//! algorithm reproduces, and region contours that tie decide which paths units take.

const THRESHOLD: usize = 16;

fn insertion_sort<T: Copy>(v: &mut [T], less: &impl Fn(&T, &T) -> bool) {
    for i in 1..v.len() {
        let val = v[i];
        if less(&val, &v[0]) {
            v.copy_within(0..i, 1);
            v[0] = val;
        } else {
            unguarded_linear_insert(v, i, less);
        }
    }
}

fn unguarded_linear_insert<T: Copy>(v: &mut [T], mut last: usize, less: &impl Fn(&T, &T) -> bool) {
    let val = v[last];
    while less(&val, &v[last - 1]) {
        v[last] = v[last - 1];
        last -= 1;
    }
    v[last] = val;
}

fn move_median_to_first<T>(
    v: &mut [T],
    result: usize,
    a: usize,
    b: usize,
    c: usize,
    less: &impl Fn(&T, &T) -> bool,
) {
    if less(&v[a], &v[b]) {
        if less(&v[b], &v[c]) {
            v.swap(result, b);
        } else if less(&v[a], &v[c]) {
            v.swap(result, c);
        } else {
            v.swap(result, a);
        }
    } else if less(&v[a], &v[c]) {
        v.swap(result, a);
    } else if less(&v[b], &v[c]) {
        v.swap(result, c);
    } else {
        v.swap(result, b);
    }
}

fn unguarded_partition<T>(
    v: &mut [T],
    mut first: usize,
    mut last: usize,
    pivot: usize,
    less: &impl Fn(&T, &T) -> bool,
) -> usize {
    loop {
        while less(&v[first], &v[pivot]) {
            first += 1;
        }
        last -= 1;
        while less(&v[pivot], &v[last]) {
            last -= 1;
        }
        if first >= last {
            return first;
        }
        v.swap(first, last);
        first += 1;
    }
}

fn adjust_heap<T: Copy>(
    v: &mut [T],
    mut hole: usize,
    len: usize,
    value: T,
    less: &impl Fn(&T, &T) -> bool,
) {
    let top = hole;
    let mut second = hole;
    while second < (len - 1) / 2 {
        second = 2 * (second + 1);
        if less(&v[second], &v[second - 1]) {
            second -= 1;
        }
        v[hole] = v[second];
        hole = second;
    }
    if len & 1 == 0 && second == (len - 2) / 2 {
        second = 2 * (second + 1);
        v[hole] = v[second - 1];
        hole = second - 1;
    }
    let mut parent = hole.wrapping_sub(1) / 2;
    while hole > top && less(&v[parent], &value) {
        v[hole] = v[parent];
        hole = parent;
        parent = hole.wrapping_sub(1) / 2;
    }
    v[hole] = value;
}

fn heap_sort<T: Copy>(v: &mut [T], less: &impl Fn(&T, &T) -> bool) {
    let len = v.len();
    if len >= 2 {
        let mut parent = (len - 2) / 2;
        loop {
            let value = v[parent];
            adjust_heap(v, parent, len, value, less);
            if parent == 0 {
                break;
            }
            parent -= 1;
        }
    }
    let mut last = len;
    while last > 1 {
        last -= 1;
        let value = v[last];
        v[last] = v[0];
        adjust_heap(v, 0, last, value, less);
    }
}

fn introsort_loop<T: Copy>(v: &mut [T], mut depth_limit: u32, less: &impl Fn(&T, &T) -> bool) {
    let mut last = v.len();
    while last > THRESHOLD {
        if depth_limit == 0 {
            heap_sort(&mut v[..last], less);
            return;
        }
        depth_limit -= 1;
        let mid = last / 2;
        move_median_to_first(v, 0, 1, mid, last - 1, less);
        let cut = unguarded_partition(v, 1, last, 0, less);
        introsort_loop(&mut v[cut..last], depth_limit, less);
        last = cut;
    }
}

pub fn cpp_sort<T: Copy>(v: &mut [T], less: impl Fn(&T, &T) -> bool) {
    if v.is_empty() {
        return;
    }
    introsort_loop(v, 2 * v.len().ilog2(), &less);
    if v.len() > THRESHOLD {
        insertion_sort(&mut v[..THRESHOLD], &less);
        for i in THRESHOLD..v.len() {
            unguarded_linear_insert(v, i, &less);
        }
    } else {
        insertion_sort(v, &less);
    }
}

#[cfg(test)]
mod tests {
    use super::cpp_sort;

    /// Hashes of the element order g++ -O2 produced with std::sort on the same inputs, full of ties.
    const EXPECTED: [(usize, u32, u64); 20] = [
        (0, 3, 0x14650fb0739d0383),
        (0, 50, 0x14650fb0739d0383),
        (1, 3, 0x44bd2bd473ccf799),
        (1, 50, 0x44bd2bd473ccf799),
        (2, 3, 0x9a65ad00c545d5d2),
        (2, 50, 0x9a691200c548b748),
        (5, 3, 0x051b1189883ec091),
        (5, 50, 0x96f75b55fefecb81),
        (16, 3, 0x66b8ed8b9b4e5ef1),
        (16, 50, 0x6baacc71c745cb99),
        (17, 3, 0xbabd7d0fb393d94f),
        (17, 50, 0x640025c2712988cf),
        (33, 3, 0x8da53005c54c40cd),
        (33, 50, 0xfa8c84824de1149d),
        (100, 3, 0x4150dcb56f8f70db),
        (100, 50, 0xdb527d907970cf6b),
        (1000, 3, 0x12f777158d8639d3),
        (1000, 50, 0x01c49df7cd8e3b7b),
        (20000, 3, 0x193ef1a3944beaed),
        (20000, 50, 0x35668b7e55c65add),
    ];

    #[test]
    fn ties_end_in_the_same_order_as_libstdcxx() {
        for (n, range, expected) in EXPECTED {
            let mut state = (n as u32 * 7).wrapping_add(range);
            let mut v: Vec<(u32, u64)> = (0..n as u64)
                .map(|i| {
                    state = state.wrapping_mul(22695477).wrapping_add(1);
                    ((state >> 16) % range, i)
                })
                .collect();
            cpp_sort(&mut v, |a, b| a.0 < b.0);
            let hash = v.iter().fold(1469598103934665603u64, |h, e| {
                (h ^ e.1).wrapping_mul(1099511628211)
            });
            assert_eq!(hash, expected, "n={n} range={range}");
        }
    }
}
