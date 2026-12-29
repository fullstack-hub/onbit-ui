//! Optional diagnostics for contents replaced by the compositor. Layer
//! identity is local to one run. Do not retain views or images during a scroll.
use super::*;

#[derive(Default)]
pub(super) struct Layers {
    samples: usize,
    last: std::collections::HashMap<usize, usize>,
    counts: std::collections::BTreeMap<String, usize>,
}

impl Layers {
    pub(super) unsafe fn sample(&mut self, view: Id) {
        let mut layer: Id = msg_send![view, layer];
        if layer.is_null() {
            return;
        }
        loop {
            let parent: Id = msg_send![layer, superlayer];
            if parent.is_null() {
                break;
            }
            layer = parent;
        }
        self.samples += 1;
        self.visit(layer, "window");
    }

    unsafe fn visit(&mut self, layer: Id, parent: &str) {
        let delegate: Id = msg_send![layer, delegate];
        let owner = if delegate.is_null() {
            parent
        } else {
            (*delegate).class().name().to_str().unwrap_or("other")
        };
        let contents: Id = msg_send![layer, contents];
        let prior = self.last.insert(layer as usize, contents as usize);
        if !contents.is_null() && prior != Some(contents as usize) {
            let bounds: NSRect = msg_send![layer, bounds];
            let scale: f64 = msg_send![layer, contentsScale];
            let kind = (*layer).class().name().to_string_lossy();
            let image = (*contents).class().name().to_string_lossy();
            let size = bounds.size;
            let key = format!(
                "{owner} {kind} {image} {:.0}x{:.0}@{scale}",
                size.width, size.height
            );
            *self.counts.entry(key).or_default() += 1;
        }
        let subs: Id = msg_send![layer, sublayers];
        if !subs.is_null() {
            let count: usize = msg_send![subs, count];
            for i in 0..count {
                let child: Id = msg_send![subs,objectAtIndex:i];
                self.visit(child, owner);
            }
        }
    }

    pub(super) fn report(self) {
        eprintln!("layer snapshots {}", self.samples);
        for (key, count) in self.counts {
            eprintln!("layer contents {count} {key}");
        }
    }
}

#[test]
fn unchanged_contents_are_counted_only_once() {
    autoreleasepool(|_| unsafe {
        let root = make(class!(NSView), frame(0., 0., 200., 100.));
        let _: () = msg_send![root,setWantsLayer:true];
        let layer: Id = msg_send![root, layer];
        let child: Id = msg_send![class!(CALayer), layer];
        let _: () = msg_send![layer,addSublayer:child];
        let mut trace = Layers::default();
        trace.sample(root);
        let n = trace.counts.values().sum::<usize>();
        for count in 1..=2 {
            let source: Id =
                msg_send![root,bitmapImageRepForCachingDisplayInRect:frame(0.,0.,4.,4.)];
            let image: Id = msg_send![source, CGImage];
            let _: () = msg_send![child,setContents:image];
            trace.sample(root);
            trace.sample(root);
            assert_eq!(trace.counts.values().sum::<usize>(), n + count);
        }
        assert_eq!(trace.samples, 5);
    });
}
