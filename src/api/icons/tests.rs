use super::shapes::SHAPES;

#[test]
fn shapes_are_square_drawings_with_names_of_their_own() {
    for (at, shape) in SHAPES.iter().enumerate() {
        let others = &SHAPES[at + 1..];
        assert!(others.iter().all(|other| other.name != shape.name));
        let view = shape.drawing.split("viewBox=\"").nth(1).unwrap();
        let view = view.split('"').next().unwrap().split(' ');
        let view = view.map(|n| n.parse::<f32>().unwrap()).collect::<Vec<_>>();
        assert_eq!((view.len(), view[2]), (4, view[3]), "{}", shape.name);
        assert!(!shape.stand_in.starts_with("waveycord"));
        assert!(shape.drawing.contains("fill=\"black\""));
    }
}
