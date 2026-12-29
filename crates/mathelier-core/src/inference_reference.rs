/// Values from SciPy.
#[test]
fn agrees_with_scipy() {
    let (a, b) = (Sample::of(&A).unwrap(), Sample::of(&B).unwrap());
    let pairs: Vec<(f64, f64)> = A.into_iter().zip(B).collect();
    check(one_mean(a, 5.0, None, Side::Both, 0.95).unwrap(), 3.050379759742784, 0.018573280170943555, Some((5.120835310571857, 5.954164689428143)));
    check(one_mean(a, 5.0, None, Side::Less, 0.95).unwrap(), 3.050379759742784, 0.9907133599145282, None);
    check(one_mean(a, 5.0, Some(0.4), Side::Greater, 0.9).unwrap(), 3.8006989488776903, 7.214425871274077e-05, Some((5.304882569264665, 5.7701174307353345)));
    check(two_means(a, b, 0.0, Side::Both, 0.99).unwrap(), 1.4937561345793184, 0.15845457927697465, Some((-0.3399454199888514, 1.0149454199888504)));
    check(paired(&pairs, 0.0, Side::Both, 0.95).unwrap(), 2.216179893533122, 0.062227085336124345, Some((-0.022606454914300578, 0.6976064549143006)));
    check(one_proportion(Count { hits: 31.0, n: 80.0 }, 0.5, Side::Both, 0.95).unwrap(), -2.0124611797498106, 0.0441713449084426, Some((0.2882456512530507, 0.49706342789244295)));
    check(two_proportions(Count { hits: 45.0, n: 100.0 }, Count { hits: 30.0, n: 90.0 }, Side::Greater, 0.95).unwrap(), 1.6427266128719296, 0.050219754989817726, Some((-0.021147316981962705, 0.2544806503152961)));
    check(independence(&[vec![20.0, 35.0], vec![30.0, 15.0], vec![25.0, 28.0]]).unwrap(), 9.205436073360602, 0.010024551582848885, None);
    check(goodness(&[18.0, 22.0, 16.0, 25.0, 12.0, 27.0].map(|v| (v, 1.0))).unwrap(), 8.100000000000001, 0.15080986287012477, None);
    check(correlation(&pairs, Side::Both, 0.95).unwrap(), 1.6511249474927707, 0.14980349157204112, Some((-0.24042853144883353, 0.906550741127285)));
}
