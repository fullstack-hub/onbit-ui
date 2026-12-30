//! Optional diagnostics for contents replaced by the compositor. Layer
//! identity is local to one run. Do not retain views or images during a scroll.
use super::*;

#[derive(Default)]
pub(super) struct Layers {
    samples: usize,
    rows: usize,
    flattened: usize,
    explicit: usize,
    backed: usize,
    children: usize,
    sets: usize,
    captions: usize,
    separate: usize,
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
        if self.samples == 1 && !delegate.is_null() && owner == "OnbitListRow" {
            self.rows += 1;
            let flat: bool = msg_send![delegate, canDrawSubviewsIntoLayer];
            self.flattened += usize::from(flat);
            let views: Id = msg_send![delegate, subviews];
            let count: usize = msg_send![views, count];
            self.children += count;
            for i in 0..count {
                let view: Id = msg_send![views, objectAtIndex:i];
                let requested: bool = msg_send![view, wantsLayer];
                let child: Id = msg_send![view, layer];
                self.explicit += usize::from(requested);
                self.backed += usize::from(!child.is_null());
            }
        }
        if self.samples == 1 && !delegate.is_null() && owner == "OnbitCaptions" {
            self.sets += 1;
            let views: Id = msg_send![delegate, subviews];
            let count: usize = msg_send![views, count];
            self.captions += count;
            for i in 0..count {
                let view: Id = msg_send![views,objectAtIndex:i];
                let child: Id = msg_send![view, layer];
                self.separate += usize::from(!child.is_null());
            }
        }
        let contents: Id = msg_send![layer, contents];
        let prior = self.last.insert(layer as usize, contents as usize);
        if !contents.is_null() && prior != Some(contents as usize) {
            let bounds: NSRect = msg_send![layer, bounds];
            let scale: f64 = msg_send![layer, contentsScale];
            let kind = (*layer).class().name().to_string_lossy();
            let image = (*contents).class().name().to_string_lossy();
            let size = bounds.size;
            let format: *const NSString = msg_send![layer, contentsFormat];
            let format = format.as_ref().map(ToString::to_string).unwrap_or_default();
            let key = format!(
                "{owner} {kind} {image} {:.0}x{:.0}@{scale} {format}",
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
        if self.rows != 0 {
            eprintln!(
                "layer rows {} sharing {} children {} explicit {} backed {}",
                self.rows, self.flattened, self.children, self.explicit, self.backed
            );
        }
        if self.sets > 0 {
            eprintln!(
                "layer groups {} captions {} separate {}",
                self.sets, self.captions, self.separate
            );
        }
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
        let format: Retained<NSString> = msg_send![child, contentsFormat];
        assert!(
            trace
                .counts
                .keys()
                .any(|key| key.ends_with(&format.to_string()))
        );
    });
}
