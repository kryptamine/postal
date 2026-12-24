use crate::{
    render::drawing::Drawing,
    render::frame_glyphs::{self, DOWN},
};

/// Rounds all four corners of a frame with a round one: a card rounded at
/// the top and square at the bottom is two boxes of the mail's.
pub fn alike(drawing: &mut Drawing) {
    for row in 0..drawing.rows() {
        for edge in drawing.edges(row, DOWN) {
            let ends = [edge.from, edge.to].map(|col| {
                let side = drawing.side(row, col, DOWN)?;
                Some([*side.first()?, *side.last()?])
            });
            let [Some(left), Some(right)] = ends else {
                continue;
            };

            let corners = [left, right].concat();
            if !corners.iter().any(|&i| drawing.round(i)) {
                continue;
            }

            for i in corners {
                let square = frame_glyphs::piece_of(drawing.arms(i));
                drawing.put(i, frame_glyphs::rounded(square));
            }
        }
    }
}
