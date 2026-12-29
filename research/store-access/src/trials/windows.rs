//! A Windows-only experiment for #416. A separate durable add-on would
//! record an acquisition. Its continuing license cannot unlock the app.

use super::{Desktop, Event, Session, SystemTime, UNIX_EPOCH};
use ::windows::Services::Store::StoreContext;
use ::windows::core::{HSTRING, Result, RuntimeType};
use windows_collections::{IIterable, IMapView};
use windows_time::DateTime;

struct TrialProduct {
    product: HSTRING,
    sku: HSTRING,
}

struct Receipt {
    licensed_sku: HSTRING,
    product: HSTRING,
    kind: HSTRING,
    owned: bool,
    skus: Vec<Sku>,
}

#[derive(Clone)]
struct Sku {
    id: HSTRING,
    subscription: bool,
    store_trial: bool,
    acquired: Option<DateTime>,
}

impl TrialProduct {
    // Products are keyed by product ID. Licenses are keyed by the full
    // SKU ID. Microsoft reserves StoreLicense.IsActive for future use.
    fn pair<P: RuntimeType + 'static, L: RuntimeType + 'static>(
        &self,
        products: &IMapView<HSTRING, P>,
        licenses: &IMapView<HSTRING, L>,
    ) -> Result<Option<(P, L)>> {
        if !products.HasKey(&self.product)? || !licenses.HasKey(&self.sku)? {
            return Ok(None);
        }
        Ok(Some((
            products.Lookup(&self.product)?,
            licenses.Lookup(&self.sku)?,
        )))
    }

    #[expect(
        dead_code,
        reason = "check the Store signatures without making a request"
    )]
    async fn read(&self, store: &StoreContext) -> Result<Option<Receipt>> {
        let kinds = IIterable::<HSTRING>::from(vec!["Durable".into()]);
        let answer = store.GetUserCollectionAsync(&kinds)?.await?;
        answer.ExtendedError()?.ok()?;
        let products = answer.Products()?;
        let licenses = store.GetAppLicenseAsync()?.await?.AddOnLicenses()?;
        let Some((product, license)) = self.pair(&products, &licenses)? else {
            return Ok(None);
        };
        let variants = product.Skus()?;
        let mut skus = Vec::new();
        for index in 0..variants.Size()? {
            let item = variants.GetAt(index)?;
            let id = item.StoreId()?;
            if id != self.sku {
                continue;
            }
            let mut store_trial = item.IsTrial()?;
            let acquired = if item.IsInUserCollection()? {
                let data = item.CollectionData()?;
                store_trial |= data.IsTrial()?;
                Some(data.AcquiredDate()?)
            } else {
                None
            };
            skus.push(Sku {
                id,
                subscription: item.IsSubscription()?,
                store_trial,
                acquired,
            });
        }
        Ok(Some(Receipt {
            licensed_sku: license.SkuStoreId()?,
            product: product.StoreId()?,
            kind: product.ProductKind()?,
            owned: product.IsInUserCollection()?,
            skus,
        }))
    }

    fn start(&self, receipt: &Receipt, now: SystemTime) -> Option<SystemTime> {
        if receipt.licensed_sku != self.sku
            || receipt.product != self.product
            || receipt.kind != "Durable"
            || !receipt.owned
        {
            return None;
        }
        let mut matching = receipt.skus.iter().filter(|item| item.id == self.sku);
        let item = matching.next()?;
        // A subscription also has kind Durable. Neither it nor a built-in
        // Store trial is the one-time acquisition proposed here.
        if matching.next().is_some() || item.subscription || item.store_trial {
            return None;
        }
        let start = SystemTime::try_from(item.acquired?).ok()?;
        (UNIX_EPOCH..=now).contains(&start).then_some(start)
    }

    // An inconclusive read cannot revoke access, extend a trial or stop
    // its clock. A confirmed revocation is a separate store event.
    fn apply(
        &self,
        app: &mut Desktop,
        session: Session,
        reply: Result<Option<Receipt>>,
        now: SystemTime,
    ) {
        let start = reply.ok().flatten().and_then(|r| self.start(&r, now));
        app.observe(session, start.map_or(Event::Check, Event::Verified), now);
    }
}

mod tests;
